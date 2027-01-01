//! What a call gives to the function.

use crate::contracts::Use;
use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{is_object, may_move, Held, Home, Uses, Want};
use crate::steps::{Line, Slot, Step};
use crate::types::Type;

impl Plain<'_> {
    /// A helper receiving a slice directly from another slice entry.
    pub(super) fn slice_call(&mut self, name: &str, line: &Line, slots: &[Slot]) -> Expr {
        let plan = &self.program.buffers[name];
        let args = slots
            .iter()
            .enumerate()
            .map(|(at, &slot)| match plan.inputs.get(&at) {
                Some((_, crate::program::BufferAccess::Read)) => self.looked_at(slot),
                _ => self.given(line, at),
            })
            .collect();
        Expr::Call { function: plan.entry.clone(), args }
    }

    /// The arguments behind the first `from`. A type that is open gets even small values by reference.
    pub(super) fn arguments(
        &mut self,
        line: &Line,
        args: &[Slot],
        open: &[usize],
        from: usize,
    ) -> Vec<Expr> {
        let args = args.iter().enumerate().skip(from);

        let args = args.map(|(at, slot)| {
            let ty = &self.body.slots[*slot].ty;
            if self.may_move(line, at, *slot) {
                return Expr::BorrowMut(Box::new(self.moving(*slot, "anything", vec![]).deref()));
            }

            match (open.contains(&(at - from)), ty) {
                (true, Type::Class(..)) if is_object(ty) => self.open_class(line, at),

                (true, ty) if ty.is_plain() => self.name(*slot).borrow(),
                // What is open stands for a whole text, and not for its characters.
                (true, Type::Str | Type::Bytes) => match self.homes.kinds[*slot] {
                    Home::View(_) => self.another(*slot).borrow(),
                    _ => self.name(*slot).borrow(),
                },

                _ => self.given(line, at),
            }
        });
        args.collect()
    }

    /// Whether the callee is only lent an argument and may move what somebody has a name for.
    fn may_move(&self, line: &Line, at: usize, slot: Slot) -> bool {
        let (Step::Call { does, .. } | Step::Try { does, .. }) = &line.step else { return false };
        let ty = &self.body.slots[slot].ty;
        self.is_behind(slot)
            && does.views().contains(&at)
            && does.name().is_some_and(|name| may_move(self.program, self.reach, &name, at, ty))
    }

    /// A generic function borrows the handle that implements its Rust trait.
    fn open_class(&mut self, line: &Line, at: usize) -> Expr {
        let want = Uses::of(self.body, &line.step).wants[at].1;
        let value = self.given_as(line, at, want);
        if want != Want::Use(Use::Keep) {
            return value;
        }

        // A moved handle becomes a temporary that can be borrowed mutably.
        let value = match self.homes.held[line.number][at].1 {
            Held::Move => Expr::block(vec![], value),
            _ => value,
        };
        Expr::BorrowMut(Box::new(value))
    }
}
