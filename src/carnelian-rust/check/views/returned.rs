//! What a function returns as a `view`, which somebody else has to keep.

use crate::check::checker::Checker;
use crate::check::views::View;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Kept, Stmt};
use crate::source::Span;

impl Checker {
    /// Checks that what a function returns as a `view` is a part of what it was given. That is known at its end, when
    /// it is clear which names never change.
    pub fn lends_out(&mut self, body: &[Stmt]) {
        let kept = Kept::new(&self.vars, body);
        let returned = kept.returned.iter();

        let wrong: Vec<(Span, bool)> = match self.view {
            View::None => return,
            View::Whole { .. } => returned.filter_map(|value| kept.not_lent(value)).collect(),
            View::Items { .. } => returned.filter_map(|value| kept.not_items(value)).collect(),
        };
        wrong.into_iter().for_each(|(span, is_named)| self.not_kept(span, is_named));
    }

    /// Says that nobody keeps what is returned, or that `is_named` belongs to the function itself.
    fn not_kept(&mut self, span: Span, is_named: bool) {
        let message = match (is_named, self.view) {
            (true, View::Items { .. }) => {
                "this list holds values of its own, or leaves this function another way, too"
            }
            (true, _) => "this belongs to the function, and is gone when it ends",
            (false, _) => "this is made here, so nobody keeps it for a `view`",
        };

        let wrong = Diagnostic::new(Kind::Type, span, message);
        let write = format!("-> {}", self.gives);
        self.found.push(wrong.or("give a value of its own", write));
    }
}
