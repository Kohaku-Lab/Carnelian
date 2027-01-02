//! Calls of functions that the program writes, by what is known of each.

use crate::homes::calls::Summary;
use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::steps::Slot;
use crate::types::Type;

impl Flow<'_> {
    /// A call of a function of the program.
    pub(super) fn of_program(
        &mut self,
        result: Option<Slot>,
        name: &str,
        changes: &[usize],
        args: &[Slot],
    ) -> Owned {
        let Some(summary) = self.summaries.get(name).cloned() else {
            changes.iter().for_each(|at| self.changes(args[*at]));
            return Owned::default();
        };

        for at in changes {
            self.changed_by(&summary, *at, args[*at]);
        }
        self.changes_by_values(&summary, args);

        let mut gives = self.here(&summary, &summary.gives, args);
        let mut kept = Vec::new();
        for (&into, owned) in &summary.keeps {
            let Some(&arg) = args.get(into) else { continue };
            let mut value = self.here(&summary, owned, args);

            // The callee's local slot number is meaningless here. The result is our name for it.
            let returns =
                |i: &Slot| *i >= summary.takes.len() && summary.gives.endpoints.contains(i);
            if let Some(slot) = result.filter(|_| owned.endpoints.iter().any(returns)) {
                value.endpoints.push(slot);
                if !gives.endpoints.contains(&slot) {
                    gives.endpoints.push(slot);
                }
            }
            kept.push((arg, value));
        }

        for (arg, owned) in kept {
            self.takes_in(arg, &owned);
        }
        gives
    }

    /// What a function changes and moves of one thing that it gets.
    fn changed_by(&mut self, summary: &Summary, at: usize, arg: Slot) {
        let own = self.body.slots[arg].ty.bare().clone();
        let types = summary.changes.get(&at).map_or(std::slice::from_ref(&own), Vec::as_slice);
        for ty in types {
            self.changes_of(arg, if summary.takes.get(at) == Some(ty) { &own } else { ty });
        }

        let moved = summary.moves.get(&at).into_iter().flatten();
        moved.for_each(|ty| self.moves_of(arg, ty));
    }

    /// What a function says about its parameters, for what it is given here.
    fn here(&self, summary: &Summary, owned: &Owned, args: &[Slot]) -> Owned {
        let mut here = Owned::default();
        let params = &args[..args.len().min(summary.takes.len())];
        for &arg in owned.endpoints.iter().filter_map(|&i| params.get(i)) {
            here.also(&self.of(arg));
        }

        for (owner, ty) in owned.itself.iter() {
            here.joins(&self.given(summary, owner, ty, args));
        }

        for (owner, ty, source) in owned.inside.sources() {
            let mut value = self.given(summary, owner, ty, args);
            if let Some(source) = source {
                value.itself.record(source, self.reach);
                value.inside.record(source, self.reach);
            }
            here.takes_in(&value);
        }
        here
    }

    /// One thing that somebody has. A parameter itself is the argument, and anything else of it is a part of that.
    fn given(&self, summary: &Summary, owner: &Owner, ty: &Type, args: &[Slot]) -> Owned {
        let Owner::Param(at) = owner else { return Owned::by(owner, ty, self.reach) };
        let owned = args.get(*at).map(|arg| self.of(*arg)).unwrap_or_default();

        let mut part = owned.part_of_any(self.reach);
        match summary.takes.get(*at) {
            Some(own) if own == ty => return owned,
            // It may be the argument under the name of a class above or a trait.
            Some(own) if self.reach.may_be(own, ty) => part.joins(&owned),
            _ => {}
        }
        part
    }
}
