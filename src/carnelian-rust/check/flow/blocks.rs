//! Blocks: what is known inside of them, and after them.

use crate::check::checker::Checker;
use crate::check::flow::{Gone, Loop, State};
use crate::check::sharing::{Heap, Nodes};
use crate::diagnostics::Diagnostic;
use crate::program::{Expr, ExprKind, Stmt, VarId};
use crate::source::Span;

/// How often a loop is read with new names for what its variables have alone. After that nothing is
/// forgotten any more, so that it comes to an end.
const KEPT: usize = 12;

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
        let mut start = start.clone();
        start.heap.vars.resize(self.vars.len(), Nodes::new());

        self.state = start;
        let lines = self.nested(inside);
        let is_over = lines.iter().any(Stmt::ends_block);
        (lines, (!is_over).then(|| self.state.clone()))
    }

    /// Goes on where these ways meet.
    pub fn meet(&mut self, ways: impl IntoIterator<Item = Option<State>>) {
        let mut met: Option<State> = None;

        for mut way in ways.into_iter().flatten() {
            match &mut met {
                Some(met) => {
                    met.heap.unify(&mut way.heap);
                    met.meet(&way);
                }
                None => met = Some(way),
            }
        }

        // The ways that are over know nothing of later variables, which are gone anyway.
        if let Some(mut met) = met {
            met.heap.vars.resize(self.vars.len(), Nodes::new());
            self.state = met;
        }
    }

    /// Leaves the body of the loop at hand. Gives what is known at each `break` and `continue`.
    fn end_of_turn(&mut self) -> Vec<State> {
        let Some(around) = self.loops.pop() else {
            return Vec::new();
        };

        // The change of the item may have been told of at the same place.
        if around.items.iter().any(|item| self.vars[*item].changes) {
            let is_new = |one: &Diagnostic| self.found.iter().all(|known| known.span != one.span);
            let wrong: Vec<Diagnostic> = around.put_off.into_iter().filter(is_new).collect();
            self.found.extend(wrong);
        }
        around.exits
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
        let base = self.state.heap.sources.len();
        for gone in &places {
            let nodes = self.nodes(&gone.place);
            self.state.heap.sources.push(nodes);
        }

        self.state.heap.enter(span);
        let held = self.held.len();
        places.iter().for_each(|gone| self.held.extend(changed_by(&gone.place)));
        let (mut is_large, mut turn) = (false, 0);
        loop {
            turn += 1;
            let start = self.state.clone();
            let (items, from, exits) = (Vec::new(), Vec::new(), Vec::new());
            let places = places.clone();
            let (is_ending, put_off) = (false, Vec::new());
            self.loops.push(Loop { span, items, places, base, from, exits, is_ending, put_off });

            let result = self.nested(|checker| body(checker));
            let exits = self.end_of_turn();

            // Where the body begins again.
            let mut ways: Vec<State> = exits.into_iter().chain([self.state.clone()]).collect();
            ways.iter_mut().for_each(|way| way.cut(vars));
            let mut end = begun_again(start.clone(), ways, span, turn <= KEPT);
            is_large |= end.heap.is_large();
            if is_large {
                end.heap.settle();
            }
            end.heap.clean();

            // Where the loop is over.
            if end == start || self.again {
                end.heap.leave(|site| site.is_in(span) && !site.is_of_turns(span));
                end.heap.sources.truncate(base);
                end.heap.vars.resize(self.vars.len(), Nodes::new());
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

/// What is known where the loop at `span` begins again, by these ways or for the first time. When it `keeps`
/// what a variable has alone, that is one object on all of them.
fn begun_again(mut start: State, mut ways: Vec<State>, span: Span, keeps: bool) -> State {
    if keeps {
        let mut heaps: Vec<&mut Heap> = ways.iter_mut().map(|way| &mut way.heap).collect();
        start.heap.keep(&mut heaps, span);
    }

    ways.iter().for_each(|way| start.meet(way));
    start.heap.age(span);
    start.heap.renew();
    start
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
