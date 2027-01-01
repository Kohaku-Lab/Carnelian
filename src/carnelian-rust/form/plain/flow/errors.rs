//! One of several errors, as another function or a `try` has them.

use std::collections::{HashMap, HashSet};

use crate::check::INIT;
use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, StmtKind};
use crate::homes::name_of;
use crate::layout::case_name;
use crate::program::{Exit, Function};
use crate::steps::{Does, Kind, Line, Slot};
use crate::types::{Signature, Type};

/// The error of the language that each file has a type of its own for.
pub const PARSE: &str = "ParseError";

/// The types and accesses of errors held by a handler.
#[derive(Default)]
pub struct Payloads {
    pub shared: HashMap<usize, HashMap<String, String>>,
    pub projected: HashSet<Slot>,
    pub exact: HashMap<Slot, String>,
    pub carriers: HashMap<Slot, Type>,
}

/// What a function or a closure gives where it fails.
#[derive(Clone, Debug, Default)]
pub struct Raises {
    /// Whether it may fail.
    is_any: bool,
    /// The function, if it raises several errors, which have a type together then.
    pub(super) several: Option<String>,
    /// The error, if there is only one.
    pub(super) only: Option<String>,
    /// The module whose callback receives a parsed error.
    parse_in: Option<String>,
}

impl Raises {
    /// A function, or a method of `class`.
    pub fn of(function: &Function, class: Option<&str>) -> Self {
        if let (true, Type::Iterator(sig)) = (function.yields, &function.gives) {
            return Self::closure(sig);
        }
        let name = name_of(&function.name, class);
        let is_any = !function.raises.is_empty();
        let several = (function.raises.len() > 1).then_some(name);
        Self { is_any, several, only: only(&function.raises), parse_in: None }
    }

    /// The error set of a function value.
    pub fn closure(signature: &Signature) -> Self {
        let several = signature.failure.clone().filter(|_| signature.raises.len() > 1);
        let parse_in = signature
            .failure
            .as_deref()
            .and_then(|ty| ty.rsplit_once("::"))
            .filter(|(path, _)| *path != "crn" && signature.raises.iter().any(|s| s == PARSE))
            .map(|(path, _)| path.to_owned());
        let is_any = !signature.raises.is_empty();
        Self { is_any, several, only: only(&signature.raises), parse_in }
    }

    /// Whether it may fail.
    pub fn is_any(&self) -> bool {
        self.is_any
    }
}

impl Plain<'_> {
    /// Keeps which function the `error` of a call comes from, where the errors need that.
    pub(in crate::form::plain) fn note_raised(&mut self, line: &Line, does: &Does, error: Slot) {
        if let Some(name) = self.raised(line, does) {
            self.raised_by.insert(error, name);
        }
    }

    /// The function or callback signature whose error type a call gives.
    pub fn raised(&self, line: &Line, does: &Does) -> Option<String> {
        match does.itself() {
            Does::New { class, .. } => Some(format!("{class}.{}", INIT)),
            Does::Iterate(_) | Does::Next { .. } | Does::Value(_) => {
                match &self.body.slots[line.step.arg(0)?].ty {
                    Type::Iterator(sig) | Type::Function(sig) => sig.failure.clone(),
                    _ => None,
                }
            }

            does => {
                let name = does.name()?;
                Some(match name.strip_suffix("::new") {
                    Some(class) => format!("{class}.{}", INIT),
                    None => name,
                })
            }
        }
    }

    /// Goes away with an error to the caller or to a `try`.
    pub fn fails(&mut self, error: Slot, value: Expr, exit: Exit) -> StmtKind {
        if let Some(types) = self.body.slots[error].ty.alternatives() {
            return self.relay_family(types, value, exit);
        }
        if let Some(ty) = self.payloads.carriers.get(&error).cloned() {
            return self.relay_family(&[ty], value, exit);
        }
        let errors = self.errors_in(error);
        if let [one] = errors.as_slice() {
            return self.sends(one, value, exit);
        }

        if matches!(exit, Exit::Caller) && self.questions {
            if let (Some(from), Some(to)) = (self.raised_by.get(&error), &self.raises.several) {
                if let Some(convert) = self.errors.conversion(from, to) {
                    let converted = Expr::call(&convert, value);
                    return self.returned(Some(Expr::call("Err", converted)));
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
        if let Some(one) = self.payloads.exact.get(&slot) {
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
            Exit::Try(number) => self.sends_carrier(number, error, error, value),

            Exit::Caller => {
                let value = match &self.raises.parse_in {
                    Some(path) if error == PARSE => {
                        let ty = format!("{path}::ParseError");
                        let history = self.program.needs.parse_history;
                        let parsed = crate::form::rust::Module::parse_error(&ty, "parsed", history);
                        Expr::Written(vec![
                            Ok("{ let parsed = ".into()),
                            Err(value),
                            Ok(format!("; {parsed} }}")),
                        ])
                    }
                    _ => value,
                };

                let several = self.raises.several.clone();
                let cases = several.map(|function| self.cases_of(&function)).unwrap_or_default();

                // A function that says one above it gives it as that.
                let by = |one: &str| one == error || self.program.is_below(error, one);
                let case = cases.into_iter().find(|(one, _)| by(one));
                let named =
                    case.as_ref().map(|(one, _)| one.clone()).or_else(|| self.raises.only.clone());
                let value = match named.filter(|one| by(one)) {
                    Some(one) => self.as_above(error, &one, value),
                    None => value,
                };
                let case = case.map(|(_, case)| case);
                let value = match case {
                    Some(case) => Expr::call(&case, value),
                    None if self.raises.several.is_some() => self.no_rust("this error here"),
                    None => value,
                };
                self.returned(Some(Expr::call("Err", value)))
            }
        }
    }

    /// Goes to a `try`, to the first of its errors that this one is. One that may be of a class below is asked.
    pub(super) fn sends_carrier(
        &mut self,
        number: usize,
        error: &str,
        source: &str,
        value: Expr,
    ) -> StmtKind {
        let all = self.caught.get(&number).cloned().unwrap_or_default();
        let covers = |name: &String| self.program.is_below(error, name);
        let mut names: Vec<String> = Vec::new();
        for name in all.iter().filter(|name| covers(name) || self.program.is_below(name, error)) {
            names.push(name.clone());
            if covers(name) {
                break;
            }
        }

        let Some(last) = names.pop().filter(|name| covers(name)) else {
            return StmtKind::Value(self.no_rust("an error that comes to no `except`"));
        };
        let leaves = |plain: &Self, name: &str, value: Expr| {
            let case = format!("{}::{}", tried(number), plain.case_in(number, name));
            let value = Some(Box::new(Expr::call(&case, value)));
            StmtKind::Value(Expr::Leave { label: format!("tried{number}"), value })
        };

        let is_asked = !names.is_empty();
        let end = if is_asked { Expr::name("error") } else { value.clone() };
        let end = if self.borrowed_payload(number, &last).is_some() {
            self.as_above(source, crate::types::builtins::ROOT_ERROR, end)
        } else {
            self.as_above(source, &last, end)
        };
        let mut goes = leaves(self, &last, end);

        // From the last one to the first, each in what is left by those before it.
        for (at, name) in names.iter().enumerate().rev() {
            let subject = if at == 0 { value.clone() } else { Expr::name("error") };
            let subject = self.matches_handler(number, source, name, subject);

            let found = leaves(self, name, Expr::name("error"));
            let arm = |pattern: &str, kind: StmtKind| Arm {
                pattern: pattern.to_owned(),
                guard: None,
                body: vec![self.at_hand(kind)],
            };
            let arms = vec![arm("Ok(error)", found), arm("Err(error)", goes)];
            goes = StmtKind::Match { takes: None, subject, arms, at: None };
        }
        goes
    }

    /// The cases of the error type of this function, if it raises several.
    pub fn cases(&self) -> Vec<String> {
        let Some(function) = &self.raises.several else { return Vec::new() };
        let cases = self.cases_of(function).into_iter().map(|(_, case)| case);
        let from = self.errors.lookup(function).map(|ty| format!("{ty}::from"));
        cases.chain(from).collect()
    }

    /// The concrete payload of an error arriving at a handler.
    pub(super) fn caught_type(&self, handlers: &[crate::steps::Caught], error: &str) -> String {
        let concrete = handlers.iter().flat_map(|h| &h.concrete).find(|(name, _)| name == error);
        concrete.map_or_else(
            || self.errors.type_of(self.program, error),
            |(_, ty)| crate::layout::rust(ty, crate::homes::Home::Own),
        )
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

/// The error of a function that raises no other.
fn only(raises: &[String]) -> Option<String> {
    let [one] = raises else { return None };
    Some(one.clone())
}

/// The name of the type for the errors that come to a `try`.
pub fn tried(number: usize) -> String {
    format!("Failed{number}")
}
