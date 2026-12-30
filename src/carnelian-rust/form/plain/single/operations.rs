//! The words in a template that depend on the types.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::steps::{Does, Line, Slot};

impl Plain<'_> {
    /// Stands in until this is written.
    pub(super) fn word(
        &mut self,
        word: &str,
        _at: Option<usize>,
        _line: &Line,
        _does: &Does,
        _args: &[Slot],
        _into: Option<Slot>,
    ) -> Expr {
        self.no_rust(word)
    }
}
