//! Registrations that take bare function items rather than closure values.

mod errors;
mod handlers;
mod sockets;
mod streams;
mod tasks;
mod variants;
mod work;

pub use work::Work;

use crate::check::checker::Checker;
use crate::check::crates::calls::{Called, Written};
use crate::imports::Callable;
use crate::program::ExprKind;
use crate::types::Type;

impl Checker {
    /// A crate call, including registrations that expect an async function item.
    pub fn call_rust(
        &mut self,
        called: Called,
        signature: &Callable,
        written: Written,
    ) -> (ExprKind, Type) {
        if let Some(checked) = self.task_call(&called, written) {
            return checked;
        }
        if let Some(checked) = self.stream_source(&called, written) {
            return checked;
        }
        if let Some(checked) = self.handler_call(&called, signature, written) {
            return checked;
        }
        self.ordinary_call(called, signature, written, None)
    }
}
