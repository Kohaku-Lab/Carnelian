//! The loans of an external call, by the slots that actually supply its inputs.

use super::{From, Uses};
use crate::program::RustCall;
use crate::steps::{Body, Slot};

impl Uses {
    /// What a crate takes and which inputs must outlive its result.
    pub(super) fn of_crate(&mut self, _body: &Body, call: &RustCall, args: &[Slot]) -> From {
        let contract = call.contract();
        let from = self.by_contract(&contract, args);
        if contract.borrows.is_empty() {
            return from;
        }

        let sources = contract.borrows.iter().filter_map(|at| args.get(*at).copied());
        From::Inside(sources.collect())
    }
}
