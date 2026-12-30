//! The loans of an external call, by the slots that actually supply its inputs.

use super::{From, Uses, Want};
use crate::contracts::Use;
use crate::imports::{Receiver, Shape};
use crate::program::RustCall;
use crate::steps::{Body, Slot};

impl Uses {
    /// What a crate takes and which inputs must outlive its result.
    pub(super) fn of_crate(&mut self, _body: &Body, call: &RustCall, args: &[Slot]) -> From {
        let contract = call.contract();
        let from = self.by_contract(&contract, args);
        if call.uses_handle() {
            if let Some((_, want)) = self.wants.first_mut() {
                *want = match call.receiver {
                    Some(Receiver::Looks) => Want::Pointer,
                    _ => Want::Use(Use::Keep),
                };
            }
        }

        if contract.borrows.is_empty() {
            return from;
        }

        let sources = contract.borrows.iter().filter_map(|at| args.get(*at).copied());
        match call.gives {
            Shape::Type(..) | Shape::Iterator(_) => From::Holding(sources.collect()),
            Shape::Path | Shape::EitherBytes | Shape::EitherText => From::New,
            Shape::TypeRef(..) if call.looks_into.is_empty() && !call.raises => From::New,
            _ => From::Inside(sources.collect()),
        }
    }
}
