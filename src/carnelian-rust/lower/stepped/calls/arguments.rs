//! How the functions of the program get what they are given.

use crate::lower::forms::Expr;
use crate::lower::stepped::{is_place, is_pointed, Stepped};
use crate::steps::Slot;
use crate::types::Type;

impl Stepped<'_, '_> {
    /// Arguments for a function that borrows even the small values of its open types.
    pub fn arguments(
        &mut self,
        args: &[Slot],
        open: &[usize],
        how: (&[usize], &[usize]),
    ) -> Vec<Expr> {
        let (views, changes) = how;

        // An open type is the pointer to an object, which is what has the traits.
        let is_object = |slot: Slot| {
            let ty = &self.body.slots[slot].ty;
            is_pointed(ty) && matches!(ty, Type::Class(..))
        };

        let lent = args.iter().enumerate().any(|(at, &slot)| {
            let is_place = is_place(&self.body.slots[self.slots.of(slot)]);
            let is_lent = self.is_view(slot) || is_place;
            views.contains(&at) && open.contains(&at) && is_object(slot) && is_lent
        });
        if lent {
            return vec![self.no_rust("an object that is lent, for a type that is open")];
        }

        let arg = |(at, &slot): (usize, &Slot)| match views.contains(&at) {
            true if open.contains(&at) && is_object(slot) => match changes.contains(&at) {
                true => self.low.lend_receiver(&self.local(slot)),
                false => self.looked_at(slot),
            },
            true if self.is_view(slot) => Expr::Name(self.name(slot)),
            true if changes.contains(&at) && is_pointed(&self.body.slots[slot].ty) => {
                Expr::BorrowMut(Box::new(self.changed(slot).deref()))
            }
            true if changes.contains(&at) => self.low.lend_receiver(&self.local(slot)),

            true if !is_pointed(&self.body.slots[slot].ty) => self.looked_at(slot),
            true => Expr::Name(self.name(slot)).method("borrow", vec![]).deref().borrow(),
            false if open.contains(&at) => self.looked_at(slot),
            false => self.passed(slot),
        };
        args.iter().enumerate().map(arg).collect()
    }

    /// An argument for a function of the program.
    pub fn passed(&self, slot: Slot) -> Expr {
        match &self.body.slots[slot].ty {
            _ if self.is_own(slot) => Expr::Name(self.name(slot)),
            Type::Any(..) if self.body.slots[self.slots.of(slot)].given.is_none() => {
                Expr::Name(self.name(slot)).method("as_ref", vec![])
            }
            ty if ty.is_plain() => Expr::Name(self.name(slot)),
            _ => self.looked_at(slot),
        }
    }
}
