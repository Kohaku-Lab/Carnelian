//! Calls of functions that the program writes, by what is known of each.

use crate::homes::calls::Summary;
use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::steps::Slot;
use crate::types::Type;

impl Flow<'_> {
    /// A call of a function of the program.
    pub(super) fn of_program(&mut self, name: &str, changes: &[usize], args: &[Slot]) -> Owned {
        let Some(summary) = self.summaries.get(name).cloned() else {
            changes.iter().for_each(|at| self.changes(args[*at]));
            return Owned::default();
        };

        for at in changes {
            self.changed_by(&summary, *at, args[*at]);
        }
        self.changes_by_values(&summary, args);

        let kept =
            summary.keeps.iter().map(|(into, owned)| (*into, self.here(&summary, owned, args)));
        let kept: Vec<(usize, Owned)> = kept.collect();
        let gives = self.here(&summary, &summary.gives, args);

        for (into, owned) in kept {
            if let Some(arg) = args.get(into) {
                self.takes_in(*arg, &owned);
            }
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
        for &arg in owned.endpoints.iter().filter_map(|&i| args.get(i)) {
            here.also(&self.of(arg));
        }

        let given = |(owner, ty): (&Owner, &Type)| self.given(summary, owner, ty, args);
        owned.itself.iter().for_each(|one| here.joins(&given(one)));
        owned.inside.iter().for_each(|one| here.takes_in(&given(one)));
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
