//! A `try` with every way through it.

use crate::check::checker::Checker;
use crate::check::failing::handling::EVERY;
use crate::check::failing::{Catching, Caught};
use crate::check::flow::State;
use crate::diagnostics::Kind;
use crate::program::{Exit, ExprKind, Handler, Rescue, Source, Stmt, StmtKind, Try};
use crate::source::Span;
use crate::syntax::tree;

/// The parts of a `try` as they are written.
pub struct Written<'a> {
    pub body: &'a [tree::Stmt],
    pub handlers: &'a [tree::Handler],
    pub otherwise: &'a [tree::Stmt],
    pub finally: &'a [tree::Stmt],
}

/// A raise can report the current error as its cause even without naming it.
fn uses_error(line: &tree::Stmt) -> bool {
    matches!(line.kind, tree::StmtKind::Raise { .. })
        || line.blocks().into_iter().flatten().any(uses_error)
}

impl Checker {
    /// Start a protected region and record the state where its calls can fail.
    pub fn start_try(
        &mut self,
        catches: Vec<String>,
        catches_all: bool,
        ignores_error: bool,
        has_finally: bool,
    ) -> usize {
        self.number_of_tries += 1;
        let number = self.number_of_tries;
        self.tries.push(Catching {
            number,
            catches,
            catches_all,
            ignores_error,
            is_open: true,
            has_finally,

            came: Vec::new(),
            concrete: Vec::new(),
            exits: Vec::new(),
            leaving: Vec::new(),
            vars: self.vars.len(),
            loops: self.loops.len(),
        });

        number
    }

    /// `try:` with all that belongs to it.
    pub fn trying(&mut self, one: &Written) -> StmtKind {
        let (catches, catches_all) = self.catches(one.handlers);
        let ignores = one.handlers.iter().any(|h| {
            h.name.is_none()
                && h.errors.iter().any(|e| e.text == EVERY)
                && !h.body.iter().any(uses_error)
        });
        let number = self.start_try(catches, catches_all, ignores, !one.finally.is_empty());
        let start = self.state.clone();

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

    /// Checks the `finally` of a `try` whose body or handlers have a `yield`.
    fn check_pauses(&mut self, body: &[Stmt], handlers: &[Handler], finally: &[Stmt]) {
        if self.yields.is_none() || finally.is_empty() {
            return;
        }
        if suspended(body).is_some() || handlers.iter().any(|h| suspended(&h.body).is_some()) {
            self.producer_cleanup(finally);
        }
    }

    /// Sends the errors of a cleanup on to whoever closes the iterator.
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

    /// The same for the sources of a walk with a `yield` in it.
    pub fn producer_walk(&mut self, source: &Source, body: &[Stmt]) {
        if self.yields.is_some() && suspended(body).is_some() {
            self.close_source(source);
        }
    }

    /// Sends on the errors of closing each source of a walk.
    fn close_source(&mut self, source: &Source) {
        match source {
            Source::Iter { of, fails: Some(f), .. } => {
                self.close_errors(f.exit, &f.errors, &f.how, of.span);
            }
            Source::Enumerate { of, .. } => self.close_source(of),
            Source::Applied(one) => self.close_source(&one.each.source),
            Source::Zip(parts, _) => parts.iter().for_each(|one| self.close_source(one)),
            _ => {}
        }
    }

    /// Sends on errors of closing that no handler in the cleanup catches.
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

    /// An `except`, which gets those of the errors that `came` for which there is none `before` it.
    fn handler(
        &mut self,
        handler: &tree::Handler,
        came: &[String],
        before: &[Handler],
        start: &State,
    ) -> (Handler, Option<State>) {
        let wanted: Vec<String> =
            handler.errors.iter().map(|name| self.handler_name(&name.text)).collect();
        let errors = self.arriving(&wanted, came, before);
        let left = self.left_over(came, before);
        self.check_handler(handler, &errors, came, &left);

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
            self.stays_hidden(name, (name.span.to(end), name.span.end), "as other:");
        }

        if let Some(name) =
            handler.name.as_ref().filter(|name| !self.names.contains_key(&name.text))
        {
            self.past.insert(name.text.clone());
        }

        let is_one = handler.errors.len() == 1 && handler.errors[0].text != EVERY;
        let concrete = self
            .tries
            .last()
            .map(|t| t.concrete.iter().filter(|(name, _)| errors.contains(name)).cloned().collect())
            .unwrap_or_default();
        (Handler { errors, concrete, is_one, var, body }, end)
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
        let through = met(ends.iter().flatten().cloned().collect());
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
            self.state.unset.retain(|var| through.unset.contains(var));
            self.state
                .sent
                .retain(|var, _| !start.sent.contains_key(var) || through.sent.contains_key(var));
        }
        lines
    }
}

/// What is known where all of these ways meet.
fn met(ways: Vec<State>) -> Option<State> {
    ways.into_iter().reduce(|mut met, way| {
        met.meet(&way);
        met
    })
}

/// The first `yield` in these lines, or in the blocks below them.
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
