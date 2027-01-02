//! What is known at one line, and what a line changes about it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner, Stored};
use crate::homes::refused;
use crate::program::Mode;
use crate::steps::{Does, Line, Link, Place, Slot, Step};
use crate::types::Type;

impl Flow<'_> {
    /// Every input needs a value, but replacing a name does not need the old one.
    pub fn check_reads(&mut self, step: &Step) {
        let mut read = |slot: Slot| {
            self.check_guards(slot, step);
            if self.state.as_ref().is_some_and(|state| state[slot].gone) {
                if let Some(name) = &self.body.slots[slot].name {
                    self.found.push(refused::gone(name, self.span));
                }
            }
        };

        match step {
            Step::Make { what, .. } => what.parts().into_iter().for_each(read),
            Step::Call { args, .. } | Step::Try { args, .. } => args.iter().copied().for_each(read),
            Step::Suspend(on) | Step::Choose { on, .. } | Step::Open { on, .. } => read(*on),
            Step::Leave { with, .. } => with.iter().copied().for_each(read),
            Step::Name { place, .. } | Step::Put { place, .. } => {
                if let Step::Put { from, .. } = step {
                    read(*from);
                    if place.path.is_empty() {
                        return;
                    }
                }

                read(place.root);
                for link in &place.path {
                    if let Link::Item(at) | Link::Key(at) = link {
                        read(*at);
                    }
                }
            }
            _ => {}
        }
    }

    /// A transferred foreign resource is no longer available through any of its aliases.
    pub fn gives_away(&mut self, slot: Slot) -> Owned {
        self.check_walk(slot);
        let kept = &self.body.slots[slot];
        if self.is_manager(slot) {
            let message = "`with` still needs this object for `__exit__`";
            let wrong = Diagnostic::new(Kind::Type, self.span, message);
            self.found.push(wrong.or("hand it over after the block", "return take(tx)"));
        }

        if self.captured.contains(&slot) && !kept.ty.is_plain() {
            let message = "this callback must be callable more than once";
            let wrong = Diagnostic::new(Kind::Type, self.span, message);
            self.found.push(wrong.or("make a fresh value for each call", "clone(...)"));
        }

        if let Some(name) = &kept.name {
            if kept.given.is_some() && !kept.is_own && !matches!(kept.ty, Type::Str | Type::Bytes) {
                self.found.push(refused::borrowed(name, &kept.ty, self.span));
            }
        }

        let mut owned = self.of(slot);
        self.transfer(slot);
        if kept.name.is_none() && owned.endpoints.as_slice() == [slot] {
            owned.endpoints.clear();
        }
        if let Some(all) = &mut self.state {
            all[slot].gone = true;
        }
        owned
    }

    /// Whether an entered scope still needs this name or a handle copied from it.
    fn is_manager(&self, slot: Slot) -> bool {
        let needs = |line: &Line| {
            let does = match &line.step {
                Step::Call { does, .. } | Step::Try { does, .. } => does,
                _ => return false,
            };
            if !matches!(does, Does::Method { name, .. } if name == "__exit__") {
                return false;
            }

            let Some(mut receiver) = line.step.arg(0) else { return false };
            for _ in 0..=self.parents.len() {
                if receiver == slot {
                    return true;
                }
                let Some(&parent) = self.parents.get(&receiver) else { break };
                receiver = parent;
            }
            false
        };
        self.around.iter().any(|one| one.closes.iter().any(needs))
    }

    /// Whose the value of a slot may be.
    pub fn of(&self, slot: Slot) -> Owned {
        self.state.as_ref().map(|all| all[slot].clone()).unwrap_or_default()
    }

    /// The same value with a possible copy site for an ownership diagnostic.
    pub fn storing(&self, slot: Slot) -> Owned {
        let mut owned = self.of(slot);
        let input = &self.body.slots[slot];
        let Some(name) = &input.name else { return owned };
        if input.ty.can_change() && owned.itself.iter().next().is_some() {
            let stored = Stored { name: name.clone(), at: self.span, ty: input.ty.clone() };
            owned.itself.record(&std::sync::Arc::new(stored), self.reach);
        }
        owned
    }

    /// No copy advice for handles or open types whose independence is not known here.
    fn can_suggest_copy(&self, ty: &Type) -> bool {
        !self.reach.within(ty).iter().any(|part| {
            matches!(
                part,
                Type::Rust(_)
                    | Type::Iterator(_)
                    | Type::Function(_)
                    | Type::Param(_)
                    | Type::Any(..)
            )
        })
    }

    /// Whose the value at a place may be.
    pub fn at(&self, place: &Place) -> Owned {
        let owned = self.of(place.root);
        match place.path.as_slice() {
            [] => owned,
            [Link::Known] => self.known(place.root, owned),
            [Link::Item(at)] if self.numbers.get(at) == Some(&-1) => match owned.last {
                Some(last) => *last,
                None => owned.part(),
            },
            _ => owned.part(),
        }
    }

    /// What may be None is the very object where it is not. One of several types is in the value that says which.
    fn known(&self, root: Slot, owned: Owned) -> Owned {
        match self.body.slots[root].ty.bare().union() {
            Some(_) => {
                let mut one = owned.part();
                one.joins(&owned);
                one
            }
            None => owned,
        }
    }

    /// Lets a slot have a value that these may have, too, as far as its type allows that.
    pub fn gets(&mut self, slot: Slot, owned: Owned) {
        let ty = &self.body.slots[slot].ty;
        let mut owned = match ty.can_observe_changes() {
            true => owned.of_type(ty, self.reach),
            false if ty.is_plain() || matches!(ty, Type::Str | Type::Bytes) => Owned::default(),
            false => owned.held().of_type(ty, self.reach),
        };
        if owned.endpoints.is_empty() && ty.foreign().is_some_and(|one| !one.is_copy) {
            owned.endpoints.push(slot);
        }
        if let Some(all) = &mut self.state {
            all[slot] = owned;
        }
    }

    /// Invalidates all paths that can still reach this endpoint.
    pub(super) fn transfer(&mut self, slot: Slot) {
        if !self.body.slots[slot].ty.foreign().is_some_and(|one| !one.is_copy) {
            return;
        }
        let roots = self.of(slot).endpoints;
        if let Some(all) = &mut self.state {
            for &root in &roots {
                all[root].outstanding = false;
            }
            for value in all {
                value.gone |= value.endpoints.iter().any(|i| roots.contains(i));
            }
        }
    }

    /// Notes that what these have is in a slot, too, from now on.
    pub fn takes_in(&mut self, slot: Slot, owned: &Owned) {
        for (owner, _) in self.of(slot).itself.iter() {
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
                if let Some(last) = &mut all[*parent].last {
                    last.takes_in(owned);
                }
                seen.push(*parent);
                next = self.parents.get(parent);
            }
        }
    }

    /// Notes that this is the last item of a list.
    pub fn ends_with(&mut self, list: Slot, owned: Owned) {
        if let Some(all) = &mut self.state {
            all[list].last = Some(Box::new(Owned { last: None, ..owned }));
        }
    }

    /// Any list of this type may have another last item now, whatever name was used. Without a type it is any
    /// list at all.
    pub fn forget_last(&mut self, ty: Option<&Type>) {
        let all = self.state.iter_mut().flatten().zip(&self.body.slots);
        for (owned, kept) in all {
            if ty.is_none_or(|ty| kept.ty.bare() == ty) {
                owned.last = None;
            }
        }
    }

    /// The number that is the other way round from one that the program writes.
    pub fn turns(&mut self, into: Slot, from: Slot) {
        if let Some(number) = self.numbers.get(&from).copied() {
            self.numbers.insert(into, -number);
        }
    }

    /// A loop still needs its source on the next round.
    pub fn check_walk(&mut self, slot: Slot) {
        if self.walking.contains(&slot) {
            if let Some(name) = &self.body.slots[slot].name {
                self.found.push(refused::walking(name, self.span));
            }
        }
    }

    /// Notes that the object in a slot changes.
    pub fn changes(&mut self, slot: Slot) {
        let ty = self.body.slots[slot].ty.bare().clone();
        self.changes_of(slot, &ty);
    }

    /// The same for an object of a type, which may be the one in the slot or something in it.
    pub fn changes_of(&mut self, slot: Slot, ty: &Type) {
        self.check_walk(slot);
        self.forget_last(Some(ty));

        let owned = self.of(slot);
        let own = self.body.slots[slot].ty.bare();
        let shares = match own == ty {
            true => owned.itself,
            // A method of a class below changes the very object.
            false if self.reach.may_be(own, ty) => owned.all(),
            false => owned.inside,
        };
        let holds = shares.iter().filter(|(_, from)| self.reach.holds(from, ty));

        // One owner may have it in several ways, and is told once.
        let mut owners: Vec<&Owner> = holds.map(|(owner, _)| owner).collect();
        owners.dedup();
        if let Some(view) = owners.iter().find(|one| matches!(one, Owner::View(_))) {
            owners = vec![*view];
        }

        for owner in owners {
            if let Owner::Param(param) = owner {
                self.summary.changes.entry(*param).or_default().push(ty.clone());
                let kept = &self.body.slots[*param];

                // Only who gives a function knows whose the things are that it gives.
                let is_function = matches!(kept.ty.bare(), Type::Function(_));
                if kept.given != Some(Mode::Read) || is_function {
                    continue;
                }
            }
            let stored = shares.source(owner, ty).filter(|_| self.can_suggest_copy(ty));
            let source = self.file.zip(stored);
            self.found.push(refused::changed(self.body, owner, slot, self.span, ty, source));
        }
    }
}
