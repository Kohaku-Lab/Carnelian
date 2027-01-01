//! Functions that are values, and generators: what they give may be something that they found around them.

use crate::homes::calls::Summary;
use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::steps::Slot;
use crate::types::Type;

impl Flow<'_> {
    /// Notes that whoever asks the iterator of this function gets an item.
    pub(in crate::homes) fn yields(&mut self, item: Slot) {
        let held = Owned { endpoints: Vec::new(), ..self.of(item).held() };
        self.summary.gives.joins(&held);
    }

    /// A function or a generator expression, by what its lines give. What they got themselves comes with each call.
    pub(in crate::homes) fn giving(&self, gives: Owned, params: &[Slot]) -> Owned {
        let held = Owned { endpoints: Vec::new(), ..gives.held() };
        held.without(|owner| matches!(owner, Owner::Param(at) if params.contains(at)))
    }

    /// A call of a function that is a value: one of its arguments, something with them in it, or what it found.
    pub(super) fn of_value(&mut self, args: &[Slot], changes: &[usize]) -> Owned {
        for &at in changes {
            self.changes(args[at]);
        }
        // An unknown callback may put any compatible input or capture in a writable argument.
        for &at in changes {
            let mut held = self.of(args[0]).part();
            for (other, &slot) in args.iter().enumerate().skip(1) {
                if at != other {
                    held.joins(&self.of(slot));
                }
            }
            self.takes_in(args[at], &held);
        }

        self.forget_last(None);
        let mut gives = self.any_of(args);
        let held = gives.clone();
        gives.takes_in(&held);

        if let Some(function) = args.first() {
            gives.joins(&self.of(*function).part());
        }
        gives
    }

    /// What a function changes of that which the functions give that it gets.
    pub(super) fn changes_by_values(&mut self, summary: &Summary, args: &[Slot]) {
        for (at, types) in &summary.changes {
            if let (Some(Type::Function(_)), Some(arg)) = (summary.takes.get(*at), args.get(*at)) {
                types.iter().for_each(|ty| self.changes_of(*arg, ty));
            }
        }
    }
}
