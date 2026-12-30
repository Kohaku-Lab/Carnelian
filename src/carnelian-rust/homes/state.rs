//! What is known at one line, and what a line changes about it.

use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::homes::refused;
use crate::program::Mode;
use crate::steps::{Link, Place, Slot};
use crate::types::Type;

impl Flow<'_> {
    /// Whose the value of a slot may be.
    pub fn of(&self, slot: Slot) -> Owned {
        self.state.as_ref().map(|all| all[slot].clone()).unwrap_or_default()
    }

    /// Whose the value at a place may be.
    pub fn at(&self, place: &Place) -> Owned {
        let owned = self.of(place.root);
        match place.path.as_slice() {
            [] => owned,
            [Link::Item(at)] if self.numbers.get(at) == Some(&-1) => match owned.last {
                Some(last) => *last,
                None => owned.part(),
            },
            _ => owned.part(),
        }
    }

    /// Lets a slot have a value that these may have, too, as far as its type allows that.
    pub fn gets(&mut self, slot: Slot, owned: Owned) {
        let ty = &self.body.slots[slot].ty;
        let owned = match ty.can_change() {
            true => owned.only(|owner| self.may_hold(owner, ty), |owner| self.may_meet(owner, ty)),
            false => self.only_inside(owned, ty),
        };
        if let Some(all) = &mut self.state {
            all[slot] = owned;
        }
    }

    /// The same for a value that never changes itself, such as a tuple with a list in it.
    fn only_inside(&self, owned: Owned, ty: &Type) -> Owned {
        match ty {
            ty if ty.is_plain() => Owned::default(),
            Type::Str | Type::Bytes | Type::BigInt => Owned::default(),
            _ => owned.held(),
        }
    }

    /// Whether what somebody has can hold something of a type.
    fn may_hold(&self, owner: &Owner, ty: &Type) -> bool {
        match owner {
            Owner::Param(slot) => self.reach.holds(&self.body.slots[*slot].ty, ty),
            Owner::File(_) => true,
        }
    }

    /// Whether something that somebody has can be in a value of a type.
    fn may_meet(&self, owner: &Owner, ty: &Type) -> bool {
        match owner {
            Owner::Param(slot) => self.reach.meet(&self.body.slots[*slot].ty, ty),
            Owner::File(_) => true,
        }
    }

    /// Notes that what these have is in a slot, too, from now on.
    pub fn takes_in(&mut self, slot: Slot, owned: &Owned) {
        for owner in &self.of(slot).itself {
            if let Owner::Param(into) = owner {
                self.summary.keeps(*into, owned);
            }
        }
        if let Some(all) = &mut self.state {
            all[slot].takes_in(owned);
            all[slot].last = None;

            // It is in everything that this is a part of, too.
            let mut seen = vec![slot];
            let mut next = self.parents.get(&slot);
            while let Some(parent) = next.filter(|one| !seen.contains(one)) {
                all[*parent].takes_in(owned);
                seen.push(*parent);
                next = self.parents.get(parent);
            }
        }
    }

    /// Notes that this is the last item of a list.
    pub fn ends_with(&mut self, list: Slot, owned: Owned) {
        if let Some(all) = &mut self.state {
            all[list].last = Some(Box::new(owned));
        }
    }

    /// The number that is the other way round from one that the program writes.
    pub fn turns(&mut self, into: Slot, from: Slot) {
        if let Some(number) = self.numbers.get(&from).copied() {
            self.numbers.insert(into, -number);
        }
    }

    /// Notes that the object in a slot changes.
    pub fn changes(&mut self, slot: Slot) {
        let ty = self.body.slots[slot].ty.bare().clone();
        self.changes_of(slot, &ty);
    }

    /// The same for an object of a type, which may be the one in the slot or something in it.
    pub fn changes_of(&mut self, slot: Slot, ty: &Type) {
        let owned = self.of(slot);
        let is_itself = self.body.slots[slot].ty.bare() == ty;
        let owners = if is_itself { owned.itself } else { owned.inside };

        let owners: Vec<&Owner> = owners.iter().filter(|one| self.may_hold(one, ty)).collect();
        for owner in owners {
            if let Owner::Param(param) = owner {
                self.summary.changes.entry(*param).or_default().push(ty.clone());
                if self.body.slots[*param].given != Some(Mode::Read) {
                    continue;
                }
            }
            self.found.push(refused::changed(self.body, owner, slot, self.span));
        }
    }
}
