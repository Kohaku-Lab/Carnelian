//! Errors: how they come to an `except`, or to the caller.

use crate::lower::errors::{case_name, PARSE};
use crate::lower::forms::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::lower::stepped::flow::lines::{ends, Frame};
use crate::lower::stepped::Stepped;
use crate::program::Exit;
use crate::steps::{Caught, Does, Kind, Line, Slot, Way};

/// The name of the type for the errors that come to a `try`.
fn failed(number: usize) -> String {
    format!("Failed{number}")
}

impl<'s> Stepped<'s, '_> {
    /// A call that may fail. Whatever it looks at is free again before anything else happens.
    pub fn tries(
        &mut self,
        into: Option<Slot>,
        (does, args): (&Does, &[Slot]),
        error: Slot,
        lines: &'s [Line],
    ) -> Vec<StmtKind> {
        let Some((made, keeps)) = self.result(into, does, args) else {
            return vec![StmtKind::Value(self.no_rust(&format!("{does:?}")))];
        };

        // Rust has a word for the program that stops with the error.
        if let [Line { step: crate::steps::Step::Leave { to: Way::Stop, with }, .. }] = lines {
            if *with == Some(error) {
                let line = self.low.line(self.span);
                let kind = &self.body.slots[error].kind;

                let stopped = match (does.itself(), kind) {
                    (Does::Crate(call), Kind::Error(errors))
                        if errors == &[crate::imports::UNIT_ERROR] =>
                    {
                        let name = Expr::Text(call.written().to_owned());
                        self.low.help(Helper::StopUnit, vec![made, name, line])
                    }
                    _ => self.low.help(Helper::Stop, vec![made, line]),
                };
                return self.takes(into, keeps(stopped));
            }
        }

        let made = self.with_errors(does, error, made, lines);

        let result = self.low.plan.fresh("result");
        let (name, value) = (result.clone(), Some(made));
        let held = StmtKind::Let { mutable: false, name, ty: None, value };
        let given = StmtKind::Last(keeps(Expr::name("value")));
        let gives = Stmt { kind: given, span: self.span };

        let takes = into.map(|into| {
            let (slot, name) = (self.slots.of(into), self.name(into));
            match self.slots.begins_here(slot) {
                true if self.slots.changes(slot) => format!("let mut {name} = "),
                true => format!("let {name} = "),
                false => format!("{name} = "),
            }
        });

        let pattern = format!("Err({})", self.error_name(error));
        let failed = Arm { pattern, guard: None, body: self.lines(lines) };
        let well = Arm { pattern: "Ok(value)".to_owned(), guard: None, body: vec![gives] };
        let (subject, arms) = (Expr::Name(result), vec![well, failed]);
        vec![held, StmtKind::Match { takes, subject, arms, at: None }]
    }

    /// Notes the error set of a call and converts a lone foreign parse error at the boundary.
    fn with_errors(&mut self, does: &Does, error: Slot, made: Expr, lines: &[Line]) -> Expr {
        let Kind::Error(raises) = &self.body.slots[error].kind else {
            return made;
        };
        let name = match does.itself() {
            Does::Function { name, .. } => self.low.errors_of(name),
            Does::Method { class, name, .. } | Does::Static { class, name, .. } => {
                format!("{class}.{name}")
            }
            _ => return made,
        };

        if self.low.parse_from(&name, raises) && raises.len() == 1 {
            return made.method("map_err", vec![Expr::name("crn::ParseError::from")]);
        }
        if let Some(set) = self.low.sets.get(&name).cloned().filter(|_| raises.len() > 1) {
            self.sets.insert(error, set);

            if let [Line {
                step: crate::steps::Step::Leave { to: Way::Failed(Exit::Caller), with },
                ..
            }] = lines
            {
                if *with == Some(error) && self.low.raises_several {
                    self.low.converts(&name, raises);
                }
            }
        }
        made
    }

    /// The name of an error in a pattern.
    fn error_name(&self, error: Slot) -> String {
        match self.slots.is_used(self.slots.of(error)) {
            true => self.name(error),
            false => "_".to_owned(),
        }
    }

    /// Lines with those for the errors that come out of them.
    pub fn catch(
        &mut self,
        number: usize,
        body: &'s [Line],

        handlers: &'s [Caught],
    ) -> Vec<StmtKind> {
        let all = handlers.iter().flat_map(|one| &one.errors);
        let cases: Vec<(String, String)> =
            all.map(|error| (case_name(error), self.type_of_error(error))).collect();
        let is_unread = |one: &Caught| !self.slots.is_used(self.slots.of(one.into));
        let (name, is_read) = (failed(number), !handlers.iter().any(is_unread));
        let types = StmtKind::OneOf { name: name.clone(), cases, is_read };

        self.frames.push(Frame::Catch(number));
        let mut tried = self.lines(body);
        self.frames.pop();

        // Without an error nothing of the rest runs.
        let done = format!("done{number}");
        let is_through = !ends(body);
        if is_through {
            let leaves = Expr::Leave { label: done.clone(), value: None };
            tried.push(Stmt { kind: StmtKind::Value(leaves), span: self.span });
        }

        let label = format!("tried{number}");
        let value = Some(Expr::Labelled { label, body: tried, end: None });
        let error = self.low.plan.fresh("failed");
        let held =
            StmtKind::Let { mutable: false, name: error.clone(), ty: Some(name.clone()), value };

        let arms = handlers.iter().flat_map(|one| {
            let pattern = self.error_name(one.into);
            let body = self.lines(&one.body);
            let arm = |error: &String| {
                let pattern = format!("{name}::{}({pattern})", case_name(error));
                Arm { pattern, guard: None, body: body.clone() }
            };
            one.errors.iter().map(arm).collect::<Vec<_>>()
        });
        let arms = arms.collect();
        let goes_on = StmtKind::Match { takes: None, subject: Expr::Name(error), arms, at: None };

        let lines = vec![types, held, goes_on];
        if !is_through {
            return lines;
        }
        let body = lines.into_iter().map(|kind| Stmt { kind, span: self.span }).collect();
        vec![StmtKind::Value(Expr::Labelled { label: done, body, end: None })]
    }

    /// The Rust type of an error inside of a function.
    fn type_of_error(&mut self, error: &str) -> String {
        if error != PARSE {
            return self.low.error_type(error);
        }
        self.low.needs(Helper::ParseError);
        "crn::ParseError".to_owned()
    }

    /// Goes away with an error.
    pub fn fails(&mut self, error: Slot, exit: Exit) -> StmtKind {
        let value = self.kept(error);

        let number = match exit {
            Exit::Try(number) => number,
            Exit::Caller => {
                let value = match self.low.raises_several {
                    true => value.method("into", vec![]),
                    false => value,
                };
                return StmtKind::Return(Some(Expr::call("Err", value)));
            }
        };

        let label = format!("tried{number}");
        let goes = |case: &str, value: Expr| {
            let value = Expr::call(&format!("{}::{case}", failed(number)), value);
            StmtKind::Value(Expr::Leave { label: label.clone(), value: Some(Box::new(value)) })
        };
        let kept = &self.body.slots[error];
        let errors = match &kept.kind {
            Kind::Error(errors) => errors.clone(),
            _ => kept.ty.key().map(str::to_owned).into_iter().collect(),
        };

        match (errors.as_slice(), self.sets.get(&error)) {
            ([one], _) => goes(&case_name(one), value),
            (several, Some(set)) => {
                let arms = several.iter().map(|one| {
                    let case = case_name(one);
                    let value = Expr::name("error");
                    let kind = match one == PARSE && set.contains("::") {
                        true => goes(&case, value.method("into", vec![])),
                        false => goes(&case, value),
                    };

                    let body = vec![Stmt { kind, span: self.span }];
                    Arm { pattern: format!("{set}::{case}(error)"), guard: None, body }
                });
                let arms = arms.collect();
                StmtKind::Match { takes: None, subject: value, arms, at: None }
            }

            _ => StmtKind::Value(self.no_rust("one of several errors")),
        }
    }
}
