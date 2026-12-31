//! A `try` with every way through it.

use crate::check::checker::Checker;
use crate::check::failing::{Catching, Caught};
use crate::check::flow::State;
use crate::diagnostics::Kind;
use crate::program::{Exit, ExprKind, Handler, Rescue, Source, Stmt, StmtKind, Try};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::ERRORS;

/// The name that stands for every error.
const EVERY: &str = "Exception";

/// The parts of a `try` as they are written.
pub struct Written<'a> {
    pub body: &'a [tree::Stmt],
    pub handlers: &'a [tree::Handler],
    pub otherwise: &'a [tree::Stmt],
    pub finally: &'a [tree::Stmt],
}

impl Checker {
    /// `try:` with all that belongs to it.
    pub fn trying(&mut self, one: &Written) -> StmtKind {
        self.number_of_tries += 1;
        let number = self.number_of_tries;
        let (catches, catches_all) = self.catches(one.handlers);
        let start = self.state.clone();

        self.tries.push(Catching {
            number,
            catches,
            catches_all,
            is_open: true,
            has_finally: !one.finally.is_empty(),

            came: Vec::new(),
            exits: Vec::new(),
            leaving: Vec::new(),
            vars: self.vars.len(),
            loops: self.loops.len(),
        });

        // The way without an error.
        let at = self.tries.len() - 1;
        let (body, through) = self.way(&start, |checker| {
            let mut lines = checker.block(one.body);
            checker.tries[at].is_open = false;
            if !lines.iter().any(Stmt::ends_block) {
                lines.extend(checker.block(one.otherwise));
            }
            lines
        });

        // The ways with one, each of which begins wherever something can fail.
        let came = std::mem::take(&mut self.tries[at].came);
        let exits = std::mem::take(&mut self.tries[at].exits);
        let caught = met(exits).unwrap_or_else(|| start.clone());

        let mut ends = vec![through];
        let mut handlers = Vec::new();
        for handler in one.handlers {
            let (handler, end) = self.handler(handler, &came, &handlers, &caught);
            handlers.push(handler);
            ends.push(end);
        }

        let finally = self.at_last(at, one.finally, ends);
        self.check_pauses(&body, &handlers, &finally);
        self.given_twice(&start, number, &body, &handlers, &finally);
        StmtKind::Try(Box::new(Try { number, body, handlers, finally }))
    }

    /// A pause in the body or a handler can start a cancellation through `finally`.
    fn check_pauses(&mut self, body: &[Stmt], handlers: &[Handler], finally: &[Stmt]) {
        if self.yields.is_none() || finally.is_empty() {
            return;
        }
        if suspended(body).is_some() || handlers.iter().any(|h| suspended(&h.body).is_some()) {
            self.producer_cleanup(finally);
        }
    }

    /// A suspended producer bypasses the handlers outside its cleanup on cancellation.
    fn producer_cleanup(&mut self, lines: &[Stmt]) {
        for line in lines {
            for value in line.values() {
                value.walk(&mut |part| {
                    if let ExprKind::Handled { raises, how, exit, .. } = &part.kind {
                        self.close_errors(*exit, raises, how, part.span);
                    }
                });
            }

            if let StmtKind::For { each, .. } = &line.kind {
                self.close_source(&each.source);
            }
            for block in line.blocks() {
                self.producer_cleanup(block);
            }
        }
    }

    /// A suspended walk releases its sources even if it never reaches the next item.
    pub fn producer_walk(&mut self, source: &Source, body: &[Stmt]) {
        if self.yields.is_some() && suspended(body).is_some() {
            self.close_source(source);
        }
    }

    /// Each side of a combined walk can fail on its last release.
    fn close_source(&mut self, source: &Source) {
        match source {
            Source::Iter { of, fails: Some(f), .. } => {
                self.close_errors(f.exit, &f.errors, &f.how, of.span);
            }
            Source::Enumerate { of, .. } => self.close_source(of),
            Source::Applied(one) => self.close_source(&one.each.source),
            Source::Zip(parts) => parts.iter().for_each(|one| self.close_source(one)),
            _ => {}
        }
    }

    /// A handler inside the cleanup still catches its errors. One outside cannot.
    fn close_errors(&mut self, exit: Exit, raises: &[String], how: &Rescue, span: Span) {
        let Exit::Try(number) = exit else { return };
        if !self.tries.iter().any(|one| one.number == number) {
            return;
        }

        match how {
            Rescue::Pass => raises.iter().for_each(|error| self.goes_on(error, span)),
            Rescue::Other(error) => {
                if let Some(name) = error.ty.key() {
                    self.goes_on(name, span);
                }
            }
            Rescue::Stop => {}
        }
    }

    /// The errors that these are for, and whether one is for all of them.
    fn catches(&mut self, handlers: &[tree::Handler]) -> (Vec<String>, bool) {
        let mut catches = Vec::new();
        let mut is_all = false;

        for name in handlers.iter().flat_map(|handler| &handler.errors) {
            let full = self.full(&name.text);
            if is_all || catches.contains(&full) {
                let message = format!("an `except` above is for `{}` already", name.text);
                self.wrong(Kind::Error, name.span, message);
            } else if name.text == EVERY {
                is_all = true;
            } else if self.is_known_error(name) {
                catches.push(full);
            }
        }
        (catches, is_all)
    }

    /// An `except`, which gets those of the errors that `came` for which there is none `before` it.
    fn handler(
        &mut self,
        handler: &tree::Handler,
        came: &[String],
        before: &[Handler],
        start: &State,
    ) -> (Handler, Option<State>) {
        let wanted: Vec<String> = handler.errors.iter().map(|name| self.full(&name.text)).collect();
        let is_for = |error: &String| wanted.iter().any(|name| name == error || name == EVERY);
        let is_free = |error: &String| !before.iter().any(|one| one.errors.contains(error));
        let errors: Vec<String> =
            came.iter().filter(|error| is_for(error) && is_free(error)).cloned().collect();

        // One that is never needed hides that something else is meant.
        for name in &handler.errors {
            let is_missing = match name.text.as_str() {
                EVERY => errors.is_empty(),
                text => !came.contains(&self.full(text)),
            };
            let is_known = name.text == EVERY || self.is_error_name(&name.text);
            if is_missing && is_known {
                let message = format!("nothing in this `try` raises `{}`", name.text);
                self.wrong(Kind::Error, name.span, message);
            }
        }

        let mut var = None;
        let (body, end) = self.way(start, |checker| {
            var = checker.error_var(handler);
            let is_one = handler.errors.len() == 1 && handler.errors[0].text != EVERY;
            checker.caught.push(Caught {
                name: handler.name.as_ref().map(|name| name.text.clone()),
                error: errors.first().filter(|_| is_one).cloned(),
                tries: checker.tries.len(),
            });

            let body = checker.block(&handler.body);
            checker.caught.pop();
            body
        });
        if let Some(name) = &handler.name {
            let end = handler.body.last().map_or(name.span, |line| line.span);
            self.stays_hidden(name, name.span.to(end), "as other:");
        }

        if let Some(name) =
            handler.name.as_ref().filter(|name| !self.names.contains_key(&name.text))
        {
            self.past.insert(name.text.clone());
        }

        let is_one = handler.errors.len() == 1 && handler.errors[0].text != EVERY;
        (Handler { errors, is_one, var, body }, end)
    }

    /// The lines behind `finally`, which come after every one of these ways, and after those that
    /// leave the `try` before its end.
    fn at_last(
        &mut self,
        at: usize,
        finally: &[tree::Stmt],
        ends: Vec<Option<State>>,
    ) -> Vec<Stmt> {
        let leaving = self.tries.pop().map_or(Vec::new(), |one| one.leaving);
        if finally.is_empty() {
            self.meet(ends);
            return Vec::new();
        }

        // What has no value where a way comes to the end of the `try`.
        let through = met(ends.iter().flatten().cloned().collect()).map(|state| state.unset);
        let count = self.vars.len();
        let is_left = !leaving.is_empty();
        self.meet(ends.into_iter().chain(leaving.into_iter().map(Some)));
        let start = self.state.clone();
        let (lines, end) = self.way(&start, |checker| checker.block(finally));
        debug_assert!(count <= self.vars.len() && at == self.tries.len());

        if let Some(span) = suspended(&lines) {
            self.wrong(Kind::Error, span, "cannot yield while closing; move yield before finally");
        }
        if let Some(line) = lines.iter().find(|line| leaves(line)) {
            let message = "`finally` is on the way out already, and this goes another way";
            self.wrong(Kind::Error, line.span, message);
        }
        if let Some(end) = end {
            self.state = end;
        }

        // Who left it finds what is so after these lines.
        if is_left {
            self.leaves(0);
            let state = self.state.clone();
            if let Some(around) = self.loops.last_mut() {
                around.exits.push(state);
            }

            for at in 0..self.tries.len() {
                let state = self.state_at(at);
                self.tries[at].exits.push(state);
            }
        }
        if let Some(through) = through {
            self.state.unset.retain(|var| through.contains(var));
        }
        lines
    }

    /// Whether a name is that of an error.
    fn is_error_name(&self, name: &str) -> bool {
        let local = self.errors.contains(&self.full(name)) || self.is_taken_error(name);
        local || ERRORS.contains(&name)
    }
}

/// What is known where all of these ways meet.
fn met(ways: Vec<State>) -> Option<State> {
    ways.into_iter().reduce(|mut met, way| {
        met.meet(&way);
        met
    })
}

/// The first suspension nested inside a cleanup.
fn suspended(lines: &[Stmt]) -> Option<Span> {
    lines.iter().find_map(|line| match line.kind {
        StmtKind::Yield(_) => Some(line.span),
        _ => line.blocks().into_iter().find_map(suspended),
    })
}

/// Whether a line, or one below it, goes away from where it stands.
fn leaves(line: &Stmt) -> bool {
    match line.kind {
        StmtKind::Return(_) | StmtKind::Raise { .. } | StmtKind::Again { .. } => true,
        _ => line.blocks().into_iter().flatten().any(leaves),
    }
}
