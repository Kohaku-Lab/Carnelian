//! One of several errors, as another function or a `try` has them.

use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, StmtKind};
use crate::layout::case_name;
use crate::program::{Exit, Function};
use crate::steps::{Does, Kind, Line, Slot};

/// The error of the language that each file has a type of its own for.
pub const PARSE: &str = "ParseError";

/// What a function or a closure gives where it fails.
#[derive(Clone, Debug, Default)]
pub struct Raises {
    /// Whether it may fail.
    is_any: bool,
    /// The function, if it raises several errors, which have a type together then.
    several: Option<String>,
    /// The module whose callback receives a parsed error.
    parse_in: Option<String>,
}

impl Raises {
    /// A function, or a method of `class`.
    pub fn of(function: &Function, class: Option<&str>) -> Self {
        let name = match class {
            Some(class) => format!("{class}.{}", function.name),
            None => function.name.clone(),
        };
        let is_any = !function.raises.is_empty();
        Self { is_any, several: (function.raises.len() > 1).then_some(name), parse_in: None }
    }

    /// The error set of a function value.
    pub fn closure(signature: &crate::types::Signature) -> Self {
        let several = signature.failure.clone().filter(|_| signature.raises.len() > 1);
        let parse_in = signature
            .failure
            .as_deref()
            .and_then(|ty| ty.rsplit_once("::"))
            .filter(|(path, _)| *path != "crn" && signature.raises.iter().any(|s| s == PARSE))
            .map(|(path, _)| path.to_owned());
        Self { is_any: !signature.raises.is_empty(), several, parse_in }
    }

    /// Whether it may fail.
    pub fn is_any(&self) -> bool {
        self.is_any
    }
}

impl Plain<'_> {
    /// A temporary view of the error that crosses this cleanup.
    pub fn exit_error(&self) -> Expr {
        let Some((
            crate::steps::Way::Failed(_) | crate::steps::Way::Cancelled,
            Some((slot, value)),
        )) = &self.departing
        else {
            return Expr::name("None");
        };
        let value = value.clone().borrow();
        if self.selected.is_some() || self.errors_in(*slot).len() < 2 {
            return Expr::Written(vec![
                Ok("Some(".into()),
                Err(value),
                Ok(" as &dyn std::error::Error)".into()),
            ]);
        }

        let cases = self.raised_by.get(slot).map(|key| self.cases_of(key)).unwrap_or_default();
        let arms = cases
            .iter()
            .map(|(_, case)| format!("{case}(error) => error as &dyn std::error::Error"));
        let choices = arms.collect::<Vec<_>>().join(", ");
        Expr::Written(vec![Ok("Some(match ".into()), Err(value), Ok(format!(" {{ {choices} }})"))])
    }

    /// The function or callback signature whose error type a call gives.
    pub fn raised(&self, line: &Line, does: &Does) -> Option<String> {
        match does.itself() {
            Does::New { class, .. } => Some(format!("{class}.{}", crate::check::INIT)),
            Does::Value => match &self.body.slots[line.step.arg(0)?].ty {
                crate::types::Type::Function(sig) => sig.failure.clone(),
                _ => None,
            },

            does => {
                let name = does.name()?;
                Some(match name.strip_suffix("::new") {
                    Some(class) => format!("{class}.{}", crate::check::INIT),
                    None => name,
                })
            }
        }
    }

    /// Goes away with an error to the caller or to a `try`.
    pub fn fails(&mut self, error: Slot, value: Expr, exit: Exit) -> StmtKind {
        let errors = self.errors_in(error);
        if let [one] = errors.as_slice() {
            return self.sends(one, value, exit);
        }

        if matches!(exit, Exit::Caller) && crate::form::nicer::Nicer::chosen().questions {
            if let (Some(from), Some(to)) = (self.raised_by.get(&error), &self.raises.several) {
                if let Some(convert) = self.errors.conversion(from, to) {
                    let converted = Expr::call(&convert, value);
                    return StmtKind::Return(Some(Expr::call("Err", converted)));
                }
            }
        }

        // Each of several goes there as what it is.
        let cases = match self.raised_by.get(&error) {
            Some(function) => self.cases_of(function),
            None => Vec::new(),
        };
        if cases.is_empty() {
            return StmtKind::Value(self.no_rust("one of several errors"));
        }

        let arms = cases.into_iter().map(|(one, case)| {
            let is_far = one == PARSE && !case.starts_with(PARSE) && case.matches("::").count() > 1;
            let value = Expr::name("error");
            let value = if is_far { Expr::call("crn::ParseError::from", value) } else { value };

            let goes = self.sends(&one, value, exit);
            Arm { pattern: format!("{case}(error)"), guard: None, body: vec![self.at_hand(goes)] }
        });
        let arms = arms.collect();
        StmtKind::Match { takes: None, subject: value, arms, at: None }
    }

    /// The errors that a slot may have.
    pub fn errors_in(&self, slot: Slot) -> Vec<String> {
        if let Some(one) = self.exact.get(&slot) {
            return vec![one.clone()];
        }
        let kept = &self.body.slots[slot];
        match &kept.kind {
            Kind::Error(errors) => errors.clone(),
            _ => kept.ty.key().map(str::to_owned).into_iter().collect(),
        }
    }

    /// Goes away with an error of which it is known which one it is.
    pub(in crate::form::plain) fn sends(
        &mut self,
        error: &str,
        value: Expr,
        exit: Exit,
    ) -> StmtKind {
        match exit {
            Exit::Try(number) => {
                let case = format!("{}::{}", tried(number), self.case_in(number, error));
                let value = Some(Box::new(Expr::call(&case, value)));
                StmtKind::Value(Expr::Leave { label: format!("tried{number}"), value })
            }
            Exit::Caller => {
                let value = match &self.raises.parse_in {
                    Some(path) if error == PARSE => Expr::Written(vec![
                        Ok("{ let parsed = ".into()), Err(value),
                        Ok(format!("; {path}::ParseError {{ message: parsed.message, __prior: parsed.__prior }} }}")),
                    ]),
                    _ => value,
                };

                let several = self.raises.several.clone();
                let cases = several.map(|function| self.cases_of(&function)).unwrap_or_default();

                let case = cases.into_iter().find(|(one, _)| one == error).map(|(_, case)| case);
                let value = match case {
                    Some(case) => Expr::call(&case, value),
                    None if self.raises.several.is_some() => self.no_rust("this error here"),
                    None => value,
                };
                self.returned(Some(Expr::call("Err", value)))
            }
        }
    }

    /// The cases of the error type of this function, if it raises several.
    pub fn cases(&self) -> Vec<String> {
        let Some(function) = &self.raises.several else { return Vec::new() };
        let cases = self.cases_of(function).into_iter().map(|(_, case)| case);
        let from = self.errors.lookup(function).map(|ty| format!("{ty}::from"));
        cases.chain(from).collect()
    }

    /// The errors of a function that raises several, each with the path to its case.
    pub(super) fn cases_of(&self, function: &str) -> Vec<(String, String)> {
        let ty = self.errors.lookup(function).unwrap_or_default();
        let cases = self.errors.cases(function).iter();
        cases.map(|(error, case)| (error.clone(), format!("{ty}::{case}"))).collect()
    }

    /// What an error is called among those that come to a `try`. Two files may each have one of this name.
    pub fn case_in(&self, number: usize, error: &str) -> String {
        let name = case_name(error);
        let all = self.caught.get(&number).map_or(&[][..], Vec::as_slice);
        let mut same = all.iter().filter(|one| case_name(one) == name);
        match same.position(|one| one == error) {
            None | Some(0) => name,
            Some(at) => format!("{name}{}", at + 1),
        }
    }
}

/// The name of the type for the errors that come to a `try`.
pub fn tried(number: usize) -> String {
    format!("Failed{number}")
}
