//! The loans of an external call, by the slots that actually supply its inputs.

use super::{From, Uses, Want};
use crate::contracts::{Contract, Use};
use crate::imports::{Receiver, Shape};
use crate::program::RustCall;
use crate::steps::{Body, Does, Slot};

impl Uses {
    /// A transfer of a borrowing value also transfers its sources.
    pub(super) fn operation(
        &mut self,
        body: &Body,
        does: &Does,
        args: &[Slot],
        contract: &Contract,
    ) -> From {
        let from = self.by_contract(contract, args);
        if matches!(does, Does::Walk | Does::WalkBack)
            && body.slots[args[0]].ty == crate::types::Type::Str
        {
            return From::Holding(vec![args[0]]);
        }
        if matches!(does, Does::HandsOver)
            && body.slots[args[0]].ty.foreign().is_some_and(|ty| ty.borrows)
        {
            return From::Holding(vec![args[0]]);
        }
        from
    }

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
            let owner = call.of.as_ref().and_then(|of| of.ty.foreign());
            if matches!(&call.gives, Shape::Type(..))
                && !call.looks_into.is_empty()
                && owner.is_some_and(|ty| ty.args.iter().any(crate::types::Type::slice_argument))
            {
                return From::Holding(vec![args[0]]);
            }
            return from;
        }

        let sources = contract.borrows.iter().filter_map(|at| args.get(*at).copied());
        match &call.gives {
            Shape::Type(..) | Shape::Iterator(_) => From::Holding(sources.collect()),
            Shape::Maybe(one) if call.raises && matches!(**one, Shape::Type(..)) => {
                From::Holding(sources.collect())
            }
            Shape::Path | Shape::EitherBytes | Shape::EitherText => From::New,
            Shape::TypeRef(..)
                if call.looks_into.is_empty() && call.temporary.is_none() && !call.raises =>
            {
                From::New
            }
            _ => From::Inside(sources.collect()),
        }
    }
}
