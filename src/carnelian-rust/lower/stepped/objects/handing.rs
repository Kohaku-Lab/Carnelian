//! Things that go from one to another, and what is in them while they change.

use crate::lower::forms::{Expr, Helper};
use crate::lower::stepped::calls::Keeps;
use crate::lower::stepped::{is_pointed, shared_as, Stepped};
use crate::lower::types::itself;
use crate::program::Mode;
use crate::steps::{Does, Slot};
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The Rust of what only goes from one to another, or behind a pointer.
    pub fn handed(&mut self, does: &Does, args: &[Slot], ty: &Type) -> Option<(Expr, Keeps)> {
        let as_it_is: Keeps = Box::new(|value| value);

        Some(match does {
            Does::HandsOver => (self.taken_out(args[0]), as_it_is),
            Does::HoldsLent => {
                let name = match self.body.slots[args[0]].given {
                    Some(Mode::Mutable) => "LentMut",
                    _ => "Lent",
                };
                let place = format!("carnelian_std::own::{name}::new");
                (Expr::call(&place, Expr::Name(self.name(args[0]))), as_it_is)
            }

            Does::Holds if matches!(ty, Type::Tuple(_)) => (self.held_parts(args[0]), as_it_is),
            Does::Holds => {
                let keeps = if is_pointed(ty) { shared_as(ty) } else { as_it_is };
                (Expr::Name(self.name(args[0])), keeps)
            }
            _ => return None,
        })
    }

    /// A tuple that came with some of its parts themselves, once each is behind a pointer.
    pub fn held_parts(&self, own: Slot) -> Expr {
        let Type::Tuple(types) = &self.body.slots[own].ty else { return Expr::Unit };

        let parts = types.iter().enumerate().map(|(at, ty)| {
            let part = Expr::Name(format!("{}.{at}", self.name(own)));
            match ty {
                Type::Own(inner) if is_pointed(inner) => shared_as(inner)(part),
                _ => part,
            }
        });
        Expr::Tuple(parts.collect())
    }

    /// The thing in a slot, for somebody who has it alone from now on.
    pub fn taken_out(&mut self, slot: Slot) -> Expr {
        let ty = &self.body.slots[slot].ty;
        if !is_pointed(ty) {
            return self.kept(slot);
        }
        let line = self.low.line(self.span);
        let name = Expr::Name(self.name(slot));

        if let Type::Class(..) = ty {
            if self.low.has_own_fields(ty) {
                let root = format!("std::rc::Rc::<carnelian_std::own::Root<{}>>::from", itself(ty));
                return self.given(Expr::call(&root, name));
            }
            let pointed = format!("std::rc::Rc::<std::cell::RefCell<{}>>::from", itself(ty));
            let pointer = Expr::call(&pointed, name);
            return self.low.help(Helper::TakeShared, vec![pointer, line]);
        }

        if ty.has_own_parts() {
            return self.given(name);
        }
        self.low.help(Helper::TakeShared, vec![name, line])
    }

    /// What a pointer to something with things right inside of it points to, for one alone.
    fn given(&self, pointer: Expr) -> Expr {
        let line = self.low.stop_at(self.span).trim_end_matches(": ").to_owned();
        let function = "carnelian_std::own::Given::given".to_owned();
        Expr::Call { function, args: vec![pointer, Expr::Text(line)] }
    }

    /// What is in the object of a slot, to call something that changes it.
    pub fn changed(&self, slot: Slot) -> Expr {
        let name = Expr::Name(self.name(slot));
        let ty = &self.body.slots[slot].ty;
        let has_parts = ty.has_own_parts() || self.low.has_own_fields(ty);

        if has_parts && !self.is_view(slot) {
            return self.low.asked(name);
        }
        match self.is_view(slot) {
            true => name,
            false => name.method("borrow_mut", vec![]),
        }
    }

    /// The same as a reference.
    pub fn changed_there(&self, slot: Slot) -> Expr {
        let changed = self.changed(slot);
        match self.is_view(slot) {
            true => changed,
            false => Expr::BorrowMut(Box::new(changed)),
        }
    }
}
