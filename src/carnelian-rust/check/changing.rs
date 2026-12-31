//! What a line changes, and what is no longer known behind it.

use crate::check::checker::Checker;
use crate::program::{Expr, VarId};
use crate::source::Span;

impl Checker {
    /// Notes that a line changes what is at `place`.
    pub fn change(&mut self, place: &Expr, span: Span) {
        let Some(root) = place.root() else { return };
        self.is_not_shown_only(place, span);
        self.check_iteration(root, span);
        self.changes(root);
    }

    /// Notes that a function may change everything in `place`, which it is lent.
    pub fn change_by_call(&mut self, place: &Expr, span: Span) {
        if place.root().is_some() {
            self.change(place, span);
            self.invalidate_under(place);
        }
    }

    /// A variable, and the ones that it is an item of.
    pub fn above(&self, var: VarId) -> Vec<VarId> {
        let mut all = vec![var];
        let mut here = var;

        while let Some(from) = self.vars[here].from.as_ref().and_then(Expr::root) {
            all.push(from);
            here = from;
        }
        all
    }

    /// Notes that a variable changes, and what it is an item of.
    fn changes(&mut self, var: VarId) {
        for one in self.above(var) {
            self.vars[one].changes = true;
            self.changed_in_body(one);
        }
    }
}
