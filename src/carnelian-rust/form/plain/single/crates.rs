//! Calls of a crate.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::imports::Shape;
use crate::program::RustCall;
use crate::steps::{Line, Slot};

impl Plain<'_> {
    /// Stands in until this is written.
    pub(super) fn of_crate(&mut self, _line: &Line, _call: &RustCall, _args: &[Slot]) -> Expr {
        self.no_rust("a call of a crate")
    }

    /// Stands in until this is written.
    pub(super) fn next(&mut self, _: &Line, _: &[Slot], _: Option<&Shape>, _: bool) -> Expr {
        self.no_rust("the next item")
    }
}
