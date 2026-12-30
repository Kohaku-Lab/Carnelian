//! Blocks: what is known inside of them, and after them.

use crate::check::checker::Checker;
use crate::check::flow::{Gone, Loop, State};
use crate::program::{Expr, ExprKind, Stmt, VarId};
use crate::source::Span;

impl Checker {
    /// Reads a block inside the one at hand. Names that get their first value there are gone after
    /// it.
    pub fn nested<T>(&mut self, inside: impl FnOnce(&mut Self) -> T) -> T {
        self.around.push(self.names.clone());
        self.depth += 1;
        let result = inside(self);
        self.depth -= 1;

        let names = self.around.pop().unwrap_or_default();
        let inner = std::mem::replace(&mut self.names, names);
        let gone = inner.into_keys().filter(|name| !self.names.contains_key(name));
        self.gone.extend(gone);
        result
    }

    /// Reads one of several ways from the same line. Gives what is known at its end, unless that is
    /// never reached.
    pub fn way(
        &mut self,
        start: &State,
        inside: impl FnOnce(&mut Self) -> Vec<Stmt>,
    ) -> (Vec<Stmt>, Option<State>) {
        self.state = start.clone();
        let lines = self.nested(inside);
        let is_over = lines.iter().any(Stmt::ends_block);
        (lines, (!is_over).then(|| self.state.clone()))
    }

    /// Goes on where these ways meet.
    pub fn meet(&mut self, ways: impl IntoIterator<Item = Option<State>>) {
        let mut met: Option<State> = None;

        for way in ways.into_iter().flatten() {
            match &mut met {
                Some(met) => met.meet(&way),
                None => met = Some(way),
            }
        }

        // The ways that are over know nothing of later variables, which are gone anyway.
        if let Some(met) = met {
            self.state = met;
        }
    }

    /// Leaves the body of the loop at hand. Gives what is known at each `break` and `continue`.
    fn end_of_turn(&mut self) -> Vec<State> {
        self.loops.pop().map(|around| around.exits).unwrap_or_default()
    }

    /// Reads the body of the loop at `span`, which goes through `places`. What is known at its end
    /// holds at its start too, so it is read again until that says nothing new.
    pub fn repeated<T>(
        &mut self,
        places: Vec<Gone>,
        span: Span,
        body: impl Fn(&mut Self) -> T,
    ) -> T {
        let (vars, found, aliases) = (self.vars.len(), self.found.len(), self.aliases.len());
        let held = self.held.len();
        places.iter().for_each(|gone| self.held.extend(changed_by(&gone.place)));
        loop {
            let start = self.state.clone();
            let (items, exits, places) = (Vec::new(), Vec::new(), places.clone());
            self.loops.push(Loop { span, items, places, exits });

            let result = self.nested(|checker| body(checker));
            let exits = self.end_of_turn();

            // Where the body begins again.
            let mut ways: Vec<State> = exits.into_iter().chain([self.state.clone()]).collect();
            ways.iter_mut().for_each(|way| way.cut(vars));
            let mut end = start.clone();
            ways.iter().for_each(|way| end.meet(way));

            // Where the loop is over.
            if end == start || self.again {
                self.state = end;
                self.held.truncate(held);
                return result;
            }

            self.vars.truncate(vars);
            self.found.truncate(found);
            self.aliases.truncate(aliases);
            self.state = end;
        }
    }
}

/// The variables that an iterator of a crate changes each time that it gives something.
fn changed_by(source: &Expr) -> Vec<VarId> {
    let mut found = Vec::new();
    source.walk(&mut |one| {
        let ExprKind::Rust(call) = &one.kind else {
            return;
        };
        let changed = call.of.as_ref().filter(|of| matches!(of.kind, ExprKind::Lend(_)));
        let root = changed.and_then(|of| of.changed().or(Some(of)).and_then(Expr::root));
        found.extend(root.filter(|root| call.looks_into.contains(root)));
    });
    found
}
