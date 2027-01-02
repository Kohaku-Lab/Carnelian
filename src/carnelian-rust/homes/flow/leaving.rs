//! The ways out of the blocks around a line, and what runs on them.

use crate::homes::flow::walk::{Flow, State};
use crate::program::Exit;
use crate::steps::{Line, Slot, Step, Way};

/// A block around a line.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// Where somebody goes who leaves it.
    behind: Way,
    /// What runs on every way out of it.
    pub closes: &'a [Line],
    /// How many loops outside of it still need what they go through.
    walking: usize,
}

impl<'a> Flow<'a> {
    /// The way out of a step that can be cancelled. Everything goes on as well.
    pub(super) fn cancels(&mut self, step: &Step) {
        let Some(Step::Leave { to, with }) = step.cancelled() else { return };
        if self.state.is_some() {
            let state = self.state.clone();
            self.leaves(to, with);
            self.state = state;
        }
    }

    /// Goes into a block. `closes` runs on every way out of it.
    pub(super) fn enters(&mut self, behind: Way, closes: &'a [Line]) {
        self.around.push(Around { behind, closes, walking: self.walking.len() });
    }

    /// Every `finally` between this line and its destination.
    fn closes_before(&mut self, to: Way) {
        let target = if let Way::Again(way) = to { Way::Behind(way) } else { to };
        let from = self.around.iter().rposition(|one| one.behind == target).map_or(0, |at| at + 1);
        if self.around[from..].iter().all(|one| one.closes.is_empty()) {
            return;
        }

        let (around, walking) = (self.around.clone(), self.walking.clone());
        for at in (from..around.len()).rev() {
            self.around.truncate(at);
            self.walking.truncate(around[at].walking);
            self.lines(around[at].closes);
        }
        (self.around, self.walking) = (around, walking);
    }

    /// Goes on somewhere else.
    pub(super) fn leaves(&mut self, to: Way, with: Option<Slot>) {
        if let (Way::Caller, Some(with)) = (to, with) {
            let owned = self.of(with);
            self.summary.gives.joins(&owned);
        }

        if !matches!(to, Way::Stop | Way::Never | Way::Ended) {
            self.closes_before(to);
        }
        let state = self.state.take();
        let there = match to {
            Way::Behind(way) => self.behind.entry(way),
            Way::Again(way) => self.again.entry(way),
            Way::Failed(Exit::Try(number)) => self.failed.entry(number),
            _ => return,
        };
        join(there.or_default(), state);
    }
}

/// Lets a state be this or another one.
pub fn join(state: &mut State, other: State) {
    match (state.as_mut(), other) {
        (Some(state), Some(other)) => {
            state.iter_mut().zip(&other).for_each(|(one, other)| one.joins(other));
        }
        (None, other) => *state = other,
        _ => {}
    }
}
