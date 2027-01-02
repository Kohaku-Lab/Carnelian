//! What a call that may fail becomes, and a `try` with its `except`s.

use crate::form::plain::flow::errors::{tried, PARSE};
use crate::form::plain::flow::lines::labelled;
use crate::form::plain::flow::Frame;
use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::imports::UNIT_ERROR;
use crate::steps::{ends, Caught, Does, Line, Slot, Step, Way};
use crate::types::Type;

impl<'a> Plain<'a> {
    /// A call that may fail, with its failure path.
    pub fn tries(
        &mut self,
        line: &Line,
        into: Option<Slot>,
        does: &Does,
        error: Slot,
        failed: &'a [Line],
    ) -> Vec<StmtKind> {
        let mut made = self.fallible(line, error);
        if self.jobs.row {
            return self.row_result(line, into, made);
        }
        if stops(failed, error) {
            let value = self.or_stops(does, error, made);
            let needs_name = |i: &Slot| !self.unread[*i] || self.body.slots[*i].ty != Type::None;

            return vec![match into.filter(needs_name) {
                Some(into) => {
                    let value = self.kept(into, value);
                    self.fill(into, value)
                }
                None => StmtKind::Value(value),
            }];
        }

        if let Some(function) = self.raised(line, does) {
            let errors = self.errors_in(error);
            if errors.iter().any(|one| one == PARSE) && self.parses_there(&function) {
                // Several of them are taken apart first.
                if errors.len() == 1 {
                    made = made.method("map_err", vec![Expr::name("crn::ParseError::from")]);
                }
            }
            self.raised_by.insert(error, function);
        }

        if self.direct_failure(into, error, failed) {
            return vec![self.error_only(error, made, failed)];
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

    /// Discard an unused payload before it reaches the handler or crosses a worker boundary.
    fn fallible(&mut self, line: &Line, error: Slot) -> Expr {
        let made = self.made(line);
        if self.errors_in(error) != [crate::imports::IGNORED_ERROR] {
            return made;
        }
        let discard = Expr::Closure { params: vec!["_".into()], value: Box::new(Expr::Unit) };
        made.method("map_err", vec![discard])
    }

    /// Whether a function is of another file. Its `ParseError` is one of this file from here on.
    fn parses_there(&mut self, function: &str) -> bool {
        let Some((path, _)) = function.rsplit_once("::") else { return false };
        if path == "crn" {
            return false;
        }
        self.parses.insert(format!("{path}::{PARSE}"));
        self.needs(Helper::ParseError);
        true
    }

    /// The value of a call, or a stop that says the error.
    pub(crate) fn or_stops(&mut self, does: &Does, error: Slot, made: Expr) -> Expr {
        let line = self.places.line(self.span);
        match does.itself() {
            Does::Crate(call) if self.errors_in(error).as_slice() == [UNIT_ERROR] => {
                let name = Expr::Text(call.written().to_owned());
                self.help(Helper::StopUnit, vec![made, name, line])
            }
            Does::Crate(_) if self.errors_in(error).as_slice() == [crate::imports::PANIC_ERROR] => {
                self.help(Helper::StopPanic, vec![made, line])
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
        self.keep_open_errors(number, handlers);
        let cases = errors
            .iter()
            .map(|error| (self.case_in(number, error), self.caught_type(handlers, error)));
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

    /// The lines of an `except`, once for each error that it is for: there it is known which one it is.
    pub(super) fn handler(&mut self, number: usize, one: &'a Caught) -> Vec<Arm> {
        let names: Vec<Slot> = one.body.iter().filter_map(|line| same(line, one.into)).collect();
        let around = self.payloads.exact.clone();

        let arms = one.errors.iter().map(|error| {
            for slot in names.iter().chain([&one.into]) {
                let held = self.borrowed_payload(number, error).is_some();
                let ty = if held { crate::types::builtins::ROOT_ERROR } else { error };
                self.payloads.exact.insert(*slot, ty.to_owned());
            }
            self.payloads.carriers.remove(&one.into);
            let concrete = one.concrete.iter().find(|(key, _)| key == error);
            if let Some([ty]) = concrete.and_then(|(_, ty)| ty.alternatives()) {
                self.payloads.carriers.insert(one.into, ty.clone());
            }

            let (case, name) = (self.case_in(number, error), self.names.of(one.into));
            let pattern = format!("{}::{case}({name})", tried(number));
            Arm { pattern, guard: None, body: self.lines(&one.body) }
        });
        let arms = arms.collect();
        self.payloads.exact = around;
        arms
    }
}

/// Whether these lines only stop the program with the error.
fn stops(lines: &[Line], error: Slot) -> bool {
    let [Line { step: Step::Leave { to: Way::Stop, with }, .. }] = lines else { return false };
    *with == Some(error)
}

/// The slot that is another name for this one from a line on.
fn same(line: &Line, slot: Slot) -> Option<Slot> {
    match &line.step {
        Step::Name { into, place } if place.root == slot && place.path.is_empty() => Some(*into),
        _ => None,
    }
}
