//! Calls that may fail, and the lines of a `try` with those of each `except`.

use crate::form::plain::flow::errors::{tried, PARSE};
use crate::form::plain::flow::lines::labelled;
use crate::form::plain::flow::Frame;
use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::imports::UNIT_ERROR;
use crate::steps::{ends, Caught, Does, Line, Slot, Step, Way};

impl<'a> Plain<'a> {
    /// A call that may fail. Whatever it looks at is free again before anything else happens.
    pub fn tries(
        &mut self,
        line: &Line,
        into: Option<Slot>,
        does: &Does,
        error: Slot,
        failed: &'a [Line],
    ) -> Vec<StmtKind> {
        let mut made = self.made(line);
        if self.jobs.row {
            return self.row_result(into, made);
        }
        if stops(failed, error) {
            let value = self.or_stops(does, error, made);
            let needs_name =
                |i: &Slot| !self.unread[*i] || self.body.slots[*i].ty != crate::types::Type::None;

            return vec![match into.filter(needs_name) {
                Some(into) => {
                    let value = self.kept(into, value);
                    self.fill(into, value)
                }
                None => StmtKind::Value(value),
            }];
        }

        if let Some(function) = raised(does) {
            let errors = self.errors_in(error);
            if errors.iter().any(|one| one == PARSE) && self.parses_there(&function) {
                // Several of them are taken apart first.
                if errors.len() == 1 {
                    made = made.method("map_err", vec![Expr::name("crn::ParseError::from")]);
                }
            }
            self.raised_by.insert(error, function);
        }

        let result = self.names.fresh("result");
        let held =
            StmtKind::Let { mutable: false, name: result.clone(), ty: None, value: Some(made) };
        let good = match into {
            Some(into) => {
                let value = self.kept(into, Expr::name("value"));
                Arm { pattern: "Ok(value)".to_owned(), guard: None, body: self.last(value) }
            }
            None => Arm { pattern: "Ok(_)".to_owned(), guard: None, body: Vec::new() },
        };

        let takes = into.map(|into| self.takes(&[into]));
        let pattern = format!("Err({})", self.names.of(error));
        let bad = Arm { pattern, guard: None, body: self.lines(failed) };
        let subject = Expr::Name(result);
        vec![held, StmtKind::Match { takes, subject, arms: vec![good, bad], at: None }]
    }

    /// Whether a function is of another file. Its `ParseError` is one of this file from here on.
    fn parses_there(&mut self, function: &str) -> bool {
        let Some((path, _)) = function.rsplit_once("::") else { return false };
        self.parses.insert(format!("{path}::{PARSE}"));
        self.needs(Helper::ParseError);
        true
    }

    /// The value of a call, or a stop that says the error.
    fn or_stops(&mut self, does: &Does, error: Slot, made: Expr) -> Expr {
        let line = self.places.line(self.span);
        match does.itself() {
            Does::Crate(call) if self.errors_in(error).as_slice() == [UNIT_ERROR] => {
                let name = Expr::Text(call.written().to_owned());
                self.help(Helper::StopUnit, vec![made, name, line])
            }
            _ => self.help(Helper::Stop, vec![made, line]),
        }
    }

    /// `let (a, b) = `, or without the `let` where one of them began before.
    pub fn takes(&self, slots: &[Slot]) -> String {
        let is_new = slots.iter().all(|slot| self.begins.begins_with(*slot, How::First));
        let names = slots.iter().map(|slot| {
            let changes = is_new && self.changing[*slot];
            format!("{}{}", if changes { "mut " } else { "" }, self.names.of(*slot))
        });

        let names: Vec<String> = names.collect();
        let word = if is_new { "let " } else { "" };
        match names.as_slice() {
            [one] => format!("{word}{one} = "),
            names => format!("{word}({}) = ", names.join(", ")),
        }
    }

    /// Lines that only give a value.
    pub fn last(&self, value: Expr) -> Vec<Stmt> {
        vec![self.at_hand(StmtKind::Last(value))]
    }

    /// Lines with those for the errors that come out of them.
    pub fn catch(
        &mut self,
        number: usize,
        body: &'a [Line],
        handlers: &'a [Caught],
    ) -> Vec<StmtKind> {
        let errors: Vec<String> = handlers.iter().flat_map(|one| one.errors.clone()).collect();
        self.caught.insert(number, errors.clone());
        let cases = errors.iter().map(|error| {
            let ty = self.errors.type_of(self.program, error);
            (self.case_in(number, error), ty)
        });
        let cases = cases.collect();
        let is_read = handlers.iter().all(|one| !self.names.of(one.into).starts_with('_'));
        let types = StmtKind::OneOf { name: tried(number), cases, is_read };

        self.frames.push(Frame::Catch(number));
        let mut lines = self.lines(body);
        self.frames.pop();
        if self.questions {
            if let Some(direct) = self.direct(number, body, handlers, &lines) {
                return direct;
            }
        }

        // Without an error nothing of the rest runs.
        let done = format!("done{number}");
        let is_through = !ends(body);
        if is_through {
            let leaves = Expr::Leave { label: done.clone(), value: None };
            lines.push(self.at_hand(StmtKind::Value(leaves)));
        }

        let value = Expr::Labelled { label: format!("tried{number}"), body: lines, end: None };
        let error = self.names.fresh("failed");
        let (name, ty) = (error.clone(), Some(tried(number)));
        let held = StmtKind::Let { mutable: false, name, ty, value: Some(value) };

        let arms = handlers.iter().flat_map(|one| self.handler(number, one)).collect();
        let goes_on = StmtKind::Match { takes: None, subject: Expr::Name(error), arms, at: None };
        let all = vec![types, held, goes_on];
        if !is_through {
            return all;
        }
        let all = all.into_iter().map(|kind| self.at_hand(kind)).collect();
        vec![labelled(done, all)]
    }

    /// The two arms of a single fallible call carry the continuation and the handler.
    fn direct(
        &mut self,
        number: usize,
        body: &[Line],
        handlers: &'a [Caught],
        lines: &[Stmt],
    ) -> Option<Vec<StmtKind>> {
        let [handler] = handlers else { return None };
        let [error] = handler.errors.as_slice() else { return None };
        let at = body.iter().position(|one| matches!(one.step, Step::Try { .. }))?;
        if body[..at].iter().any(|l| !matches!(l.step, Step::Make { .. })) {
            return None;
        }
        let Step::Try { error: slot, failed, .. } = &body[at].step else { return None };

        let [Line {
            step: Step::Leave { to: Way::Failed(crate::program::Exit::Try(id)), with }, ..
        }] = failed.as_slice()
        else {
            return None;
        };

        if *id != number
            || *with != Some(*slot)
            || self.errors_in(*slot) != std::slice::from_ref(error)
        {
            return None;
        }

        if body[at + 1..].iter().any(|line| !straight(line)) {
            return None;
        }
        let at = lines.iter().position(|line| matches!(line.kind, StmtKind::Match { .. }))?;
        let StmtKind::Match { takes, subject, arms, .. } = &lines[at].kind else { return None };
        let [ok, _] = arms.as_slice() else { return None };
        let pattern = success(takes.as_deref(), ok)?;
        let good = Arm { pattern, guard: None, body: lines[at + 1..].to_vec() };

        let mut bad = self.handler(number, handler).pop()?;
        bad.pattern = format!("Err({})", self.names.of(handler.into));
        let mut before = lines[..at].to_vec();
        let subject = result(&mut before, subject);

        let arms = vec![good, bad];
        let at = Some(lines[at].span);
        let kind = StmtKind::Match { takes: None, subject, arms, at };
        if before.is_empty() {
            return Some(vec![kind]);
        }
        before.push(self.at_hand(kind));
        Some(vec![StmtKind::Value(Expr::block(before, Expr::Unit))])
    }

    /// The lines of an `except`, once for each error that it is for: there it is known which one it is.
    fn handler(&mut self, number: usize, one: &'a Caught) -> Vec<Arm> {
        let names: Vec<Slot> = one.body.iter().filter_map(|line| same(line, one.into)).collect();
        let around = self.exact.clone();

        let arms = one.errors.iter().map(|error| {
            for slot in names.iter().chain([&one.into]) {
                self.exact.insert(*slot, error.clone());
            }
            let (case, name) = (self.case_in(number, error), self.names.of(one.into));
            let pattern = format!("{}::{case}({name})", tried(number));
            Arm { pattern, guard: None, body: self.lines(&one.body) }
        });
        let arms = arms.collect();
        self.exact = around;
        arms
    }
}

/// A step with no other route to the handler.
fn straight(line: &Line) -> bool {
    matches!(
        line.step,
        Step::Make { .. }
            | Step::Name { .. }
            | Step::Put { .. }
            | Step::Call { .. }
            | Step::Leave { to: Way::Caller, .. }
    )
}

/// A plain binding that can be moved from the left of the match to its success pattern.
fn success(takes: Option<&str>, ok: &Arm) -> Option<String> {
    match (takes, ok.body.as_slice()) {
        (None, []) => Some("Ok(_)".into()),
        (Some(takes), [Stmt { kind: StmtKind::Last(Expr::Name(value)), .. }])
            if value == "value" =>
        {
            let binding = takes.strip_prefix("let ")?.strip_suffix(" = ")?;
            Some(format!("Ok({binding})"))
        }
        _ => None,
    }
}

/// A call that borrows a cell gives back its loan before the first line of either arm.
fn result(before: &mut Vec<Stmt>, subject: &Expr) -> Expr {
    if let (
        Some(Stmt { kind: StmtKind::Let { name, value: Some(call), .. }, .. }),
        Expr::Name(result),
    ) = (before.last(), subject)
    {
        if name == result && !crate::form::inline::holds(call) {
            let value = call.clone();
            before.pop();
            return value;
        }
    }
    subject.clone()
}

/// Whether these lines only stop the program with the error.
fn stops(lines: &[Line], error: Slot) -> bool {
    let [Line { step: Step::Leave { to: Way::Stop, with }, .. }] = lines else { return false };
    *with == Some(error)
}

/// The function of the program whose errors a call gives.
fn raised(does: &Does) -> Option<String> {
    match does.itself() {
        Does::New { class, .. } => Some(format!("{class}.{}", crate::check::INIT)),
        does => {
            let name = does.name()?;
            Some(match name.strip_suffix("::new") {
                Some(class) => format!("{class}.{}", crate::check::INIT),
                None => name,
            })
        }
    }
}

/// The slot that is another name for this one from a line on.
fn same(line: &Line, slot: Slot) -> Option<Slot> {
    match &line.step {
        Step::Name { into, place } if place.root == slot && place.path.is_empty() => Some(*into),
        _ => None,
    }
}
