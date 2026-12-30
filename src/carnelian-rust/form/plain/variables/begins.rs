//! Where each variable begins.

use std::collections::BTreeMap;

use crate::form::plain::variables::seen::{look, How, Seen};
use crate::steps::{Body, Make, Slot, Step};

/// The lines at which the variables of a function begin.
#[derive(Debug, Default)]
pub struct Begins {
    /// By the number of a line, those that begin before it and get their value further in.
    before: BTreeMap<usize, Vec<Slot>>,
    /// What happens to a slot where it begins with its value.
    with: BTreeMap<Slot, How>,
}

impl Begins {
    /// Looks through the steps of a function.
    pub fn new(body: &Body) -> Self {
        let mut all: Vec<Vec<Seen>> = vec![Vec::new(); body.slots.len()];
        look(body, &body.lines, &mut Vec::new(), &mut |slot, seen| all[slot].push(seen));

        let mut begins = Self::default();
        let params = params(body);
        for (slot, seen) in all.iter().enumerate().filter(|(slot, _)| !params.contains(slot)) {
            begins.settle(slot, seen);
        }
        begins
    }

    /// The variables that begin before a line without a value.
    pub fn before(&self, line: usize) -> &[Slot] {
        self.before.get(&line).map_or(&[], Vec::as_slice)
    }

    /// Whether a variable begins where this happens to it.
    pub fn begins_with(&self, slot: Slot, how: How) -> bool {
        self.with.get(&slot) == Some(&how)
    }

    /// Finds where one variable begins.
    fn settle(&mut self, slot: Slot, seen: &[Seen]) {
        // Where each of its values comes in a branch, none of them is known to be the first.
        let is_first = |one: &&Seen| one.how == How::First;
        let how = if seen.iter().any(|one| is_first(&one)) { How::First } else { How::Again };
        let values: Vec<&Seen> = seen.iter().filter(|one| one.how == how).collect();
        let Some(one) = values.first() else { return };

        // Each value may have a variable of its own if nobody needs it further out.
        let count = |seen: &Seen| values.iter().filter(|value| value.covers(seen)).count();
        if seen.iter().all(|seen| count(seen) == 1) {
            self.with.insert(slot, how);
            return;
        }

        // Otherwise it begins in the innermost block that is around all of them.
        let shares = |a: &Seen, depth: usize| {
            seen.iter()
                .all(|b| b.path.get(depth).map(|at| at.0) == a.path.get(depth).map(|at| at.0))
        };
        let depth = (0..one.path.len()).take_while(|depth| shares(one, *depth)).count();
        let lines = seen.iter().filter_map(|seen| seen.path.get(depth.saturating_sub(1)));
        if let Some(line) = lines.map(|(_, line)| *line).min() {
            self.before.entry(line).or_default().push(slot);
        }
    }
}

/// The slots that the head of a function or of a closure has.
pub fn params(body: &Body) -> Vec<Slot> {
    let given = body.slots.iter().enumerate().filter(|(_, kept)| kept.given.is_some());
    let mut all: Vec<Slot> = given.map(|(slot, _)| slot).collect();

    let mut open: Vec<_> = body.lines.iter().collect();
    while let Some(line) = open.pop() {
        if let Step::Make { what: Make::Closure { params, .. }, .. } = &line.step {
            all.extend(params);
        }
        open.extend(line.step.below().into_iter().flatten());
    }
    all
}
