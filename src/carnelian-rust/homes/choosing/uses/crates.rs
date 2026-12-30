//! The slots used by a call of a crate.

use crate::contracts::{Runs, Use};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::program::RustCall;
use crate::steps::{Body, Slot};
use crate::types::Type;

impl Uses {
    /// A call of a crate, which borrows what it gets and may call the functions among that.
    pub(super) fn of_crate(&mut self, body: &Body, call: &RustCall, args: &[Slot]) -> From {
        let ty = |slot: Slot| &body.slots[slot].ty;
        let has_of = usize::from(call.of.is_some());
        let changed = |at: usize| match call.of.iter().chain(&call.args).nth(at) {
            Some(value) => matches!(value.kind, crate::program::ExprKind::Lend(_)),
            None => false,
        };

        for (at, &arg) in args.iter().enumerate() {
            let is_function = matches!(ty(arg), Type::Function(_)) && at >= has_of;
            self.runs.extend(is_function.then_some(Runs::Calls));
            let want = if changed(at) { Use::Change } else { Use::Look };
            self.wants.push((arg, Want::Use(want)));
        }
        match call.looks_into.is_empty() && !call.lends_items() {
            true => From::Anyone,
            false => From::Inside(args.to_vec()),
        }
    }
}
