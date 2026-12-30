//! Where each slot is needed: which ones are the same variable, and in which block each begins.

use std::collections::{HashMap, HashSet};

use crate::lower::stepped::flow::repeats::repeated;
use crate::lower::stepped::flow::seen::{below, look, Block, How, Seen};
use crate::lower::stepped::{is_pointed, is_pointer};
use crate::steps::{Body, Does, Kept, Line, Slot, Step};

/// What is known about the slots of a function.
#[derive(Debug, Default)]
pub struct Slots {
    /// The slot that each one is the same variable as.
    same: Vec<Slot>,
    /// The blocks in which a variable begins, with the line, and whether it has its value there at once.
    begins: HashMap<(Block, usize), Vec<(Slot, bool)>>,

    /// Those that begin right where they get their value, wherever that is.
    at_once: HashSet<Slot>,
    /// Those of them that only ever get another value, each in a branch of its own.
    put_at_once: HashSet<Slot>,
    changes: HashSet<Slot>,
    used: HashSet<Slot>,
    replaced: HashSet<Slot>,
    /// Unnamed pointers assigned once, at their last use in the block that made them.
    pub movable: HashSet<Slot>,
}

impl Slots {
    /// Looks through the steps of a function.
    pub fn new(body: &Body) -> Self {
        let mut all = Vec::new();
        look(&body.lines, &mut Vec::new(), false, &mut |slot, seen| all.push((slot, seen)));

        let mut slots = Slots { same: same(body, &all), ..Slots::default() };
        let mut joined: Vec<Vec<Seen>> = vec![Vec::new(); body.slots.len()];
        for (slot, seen) in all {
            if seen.other.is_none_or(|other| slots.of(other) != slots.of(slot)) {
                joined[slots.of(slot)].push(seen);
            }
        }

        for (slot, seen) in joined.into_iter().enumerate() {
            let kept = &body.slots[slot];
            let moves = matches!(seen.as_slice(), [first, reads @ .., last]
                if first.how == How::First && last.how == How::Assigned
                && first.around == last.around && reads.iter().all(|one| one.how == How::Used));
            if moves && kept.name.is_none() && is_pointer(kept) {
                slots.movable.insert(slot);
            }
            slots.settle(slot, &seen, kept.given.is_some());
        }

        slots.changes = repeated(body, &slots);
        slots
    }

    /// Notes where a variable begins.
    fn settle(&mut self, slot: Slot, seen: &[Seen], is_given: bool) {
        let read = |one: &Seen| matches!(one.how, How::Used | How::Assigned | How::Within);
        if seen.iter().any(read) {
            self.used.insert(slot);
        }

        let mut here = seen.iter().filter(|one| one.how != How::Within);
        if let (Some(first), Some(next)) = (here.next(), here.next()) {
            let is_next = first.around == next.around && first.at < next.at;
            if is_next && first.how == How::First && next.how == How::Again {
                self.replaced.insert(slot);
            }
        }
        let gets = |how: How| seen.iter().filter(move |one| one.how == how).collect::<Vec<_>>();

        let firsts = match gets(How::First) {
            // Each of its values comes in a branch, and none of them is known to be the first.
            none if none.is_empty() => gets(How::Again),
            firsts => firsts,
        };
        if is_given || firsts.is_empty() {
            return;
        }

        // Each of several first values may have a variable of its own, when nobody needs it further out.
        let is_below = |outer: &Seen, inner: &Seen| inner.around.starts_with(&outer.around);
        let count = |one: &Seen| firsts.iter().filter(|first| is_below(first, one)).count();
        if seen.iter().all(|one| count(one) == 1) {
            self.at_once.insert(slot);
            if firsts.iter().all(|one| one.how == How::Again) {
                self.put_at_once.insert(slot);
            }
            return;
        }

        let mut home = firsts[0].around.clone();
        for one in seen {
            let common = home.iter().zip(&one.around).take_while(|(a, b)| a == b).count();
            home.truncate(common);
        }
        let first_line = |one: &Seen| if one.around.len() == home.len() { one.at } else { 0 };
        let line = seen.iter().map(first_line).min().unwrap_or(0);
        let block = home.last().map_or(0, |(block, _)| *block);
        self.begins.entry((block, line)).or_default().push((slot, false));
    }

    /// The slot that stands for this one.
    pub fn of(&self, slot: Slot) -> Slot {
        self.same[slot]
    }

    /// The variables that begin before a line, and get their value further in.
    pub fn before(&self, block: Block, line: usize) -> Vec<Slot> {
        let all = self.begins.get(&(block, line)).into_iter().flatten();
        all.map(|(slot, _)| *slot).collect()
    }

    /// Whether a variable begins where it gets its value.
    pub fn begins_here(&self, slot: Slot) -> bool {
        self.at_once.contains(&slot)
    }

    /// Whether a variable begins where it gets another value, as it never had one before.
    pub fn begins_by_put(&self, slot: Slot) -> bool {
        self.put_at_once.contains(&slot)
    }

    /// Whether a variable gets another value.
    pub fn changes(&self, slot: Slot) -> bool {
        self.changes.contains(&slot)
    }

    /// Whether nobody looks at its first value.
    pub fn is_replaced(&self, slot: Slot) -> bool {
        self.replaced.contains(&slot)
    }

    /// Whether anything looks at it.
    pub fn is_used(&self, slot: Slot) -> bool {
        self.used.contains(&slot)
    }
}

/// The slot that each one is the same variable as: one that only names all of another, where neither ever
/// gets another value.
fn same(body: &Body, all: &[(Slot, Seen)]) -> Vec<Slot> {
    let mut written = vec![false; body.slots.len()];
    let mut changing = vec![false; body.slots.len()];
    for (slot, seen) in all {
        match seen.how {
            How::First if !written[*slot] => written[*slot] = true,
            How::First | How::Again => changing[*slot] = true,
            How::Assigned | How::Used | How::Within => {}
        }
    }

    // An object that is handed over has to have no other name, so each of them counts there.
    let gives_away = hands_over(&body.lines);
    let is_pointer = |kept: &Kept| match gives_away {
        true => is_pointed(&kept.ty) && !kept.is_view && !kept.is_own,
        false => is_pointer(kept),
    };

    let mut same: Vec<Slot> = (0..body.slots.len()).collect();
    names(&body.lines, &mut |into, from| {
        let from = same[from];
        if changing[into] || changing[from] || body.slots[into].given.is_some() {
            return;
        }

        // Two distinct names for a shared object keep two pointers.
        let has_name =
            |slot: Slot| body.slots[slot].name.as_ref().is_some_and(|name| !name.contains('.'));
        if has_name(from) && has_name(into) && is_pointer(&body.slots[from]) {
            return;
        }

        let (kept, gone) = match has_name(from) || !has_name(into) {
            true => (from, into),
            false => (into, from),
        };
        same.iter_mut().filter(|one| **one == gone).for_each(|one| *one = kept);
    });
    same
}

/// Whether something leaves its pointer in these lines.
fn hands_over(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Call { does: Does::HandsOver, .. } => true,
        step => step.below().into_iter().any(hands_over),
    })
}

/// Every line that names all of a slot, from the first on.
fn names(lines: &[Line], found: &mut dyn FnMut(Slot, Slot)) {
    for line in lines {
        match &line.step {
            Step::Name { into, place } if place.path.is_empty() => found(*into, place.root),
            step => below(step).into_iter().for_each(|(lines, _)| names(lines, found)),
        }
    }
}
