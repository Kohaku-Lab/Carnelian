//! Where each slot is needed: which ones are the same variable, and in which block each begins.

use std::collections::{HashMap, HashSet};

use crate::lower::stepped::flow::repeats::repeated;
use crate::lower::stepped::{is_pointed, is_pointer};
use crate::steps::{Body, Does, Kept, Line, Link, Make, Place, Slot, Step};

/// A block, by the place of its lines in memory. The steps do not move while they are written.
pub type Block = usize;

/// The block of these lines.
pub fn block_of(lines: &[Line]) -> Block {
    lines.as_ptr() as usize
}

/// What happens to a slot at a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It gets its value.
    First,
    /// It gets another one.
    Again,
    Used,
    /// An assignment takes this slot as its value.
    Assigned,
}

/// One time that a slot is named, with the blocks around it, and whether each repeats.
#[derive(Clone, Debug)]
struct Seen {
    how: How,
    around: Vec<(Block, bool)>,
    /// The line of the innermost block.
    at: usize,
    /// Where the line only lets one slot be all of another, that other one.
    other: Option<Slot>,
}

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
<<<<<<< HEAD
            let moves = matches!(seen.as_slice(), [first, reads @ .., last]
                if first.how == How::First && last.how == How::Assigned
                && first.around == last.around && reads.iter().all(|one| one.how == How::Used));
            if moves && kept.name.is_none() && is_pointer(kept) {
=======
            let once = matches!(seen.as_slice(), [first, last] if first.how == How::First
                && last.how == How::Used && first.around == last.around);
            if once && kept.name.is_none() && is_pointer(kept) {
>>>>>>> 36c0092f (wip(own): objects right inside of a list)
                slots.movable.insert(slot);
            }
            slots.settle(slot, &seen, kept.given.is_some());
        }
        slots.changes = repeated(body, &slots);
        slots
    }

    /// Notes where a variable begins.
    fn settle(&mut self, slot: Slot, seen: &[Seen], is_given: bool) {
        let overwritten = matches!(seen, [first, next, ..] if first.how == How::First
            && next.how == How::Again && first.around == next.around && first.at < next.at);
        let read = |one: &Seen| matches!(one.how, How::Used | How::Assigned);
        if !overwritten && seen.iter().any(read) {
            self.used.insert(slot);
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
            How::Assigned | How::Used => {}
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

/// The blocks right below a step, and whether each repeats.
pub fn below(step: &Step) -> Vec<(&[Line], bool)> {
    let repeats = matches!(step, Step::Loop { .. } | Step::Make { .. });
    step.below().into_iter().map(|lines| (lines, repeats)).collect()
}

/// Gives every time that a slot is named.
fn look(
    lines: &[Line],
    around: &mut Vec<(Block, bool)>,
    repeats: bool,
    found: &mut dyn FnMut(Slot, Seen),
) {
    around.push((block_of(lines), repeats));

    for (at, line) in lines.iter().enumerate() {
        let ends = match &line.step {
            Step::Name { into, place } if place.path.is_empty() => Some((*into, place.root)),
            _ => None,
        };
        in_step(&line.step, &mut |slot, how| {
            let other = ends.map(|(into, from)| if slot == into { from } else { into });
            found(slot, Seen { how, around: around.clone(), at, other });
        });

        for (lines, repeats) in below(&line.step) {
            look(lines, around, repeats, found);
        }
    }
    around.pop();
}

/// The slots that a step itself names.
fn in_step(step: &Step, found: &mut dyn FnMut(Slot, How)) {
    match step {
        Step::Make { into, what } => {
            // What a closure looks at is seen where its lines do.
            if !matches!(what, Make::Closure { .. }) {
                what.parts().into_iter().for_each(|one| found(one, How::Used));
            }
            found(*into, How::First);
        }

        Step::Name { into, place } => {
            in_place(place, found);
            found(*into, How::First);
        }

        Step::Put { place, from } => {
            found(*from, How::Assigned);
            match place.path.is_empty() {
                true => found(place.root, How::Again),
                false => in_place(place, found),
            }
        }

        Step::Call { into, args, .. } => {
            args.iter().for_each(|arg| found(*arg, How::Used));
            into.iter().for_each(|into| found(*into, How::First));
        }
        Step::Try { into, args, error, .. } => {
            args.iter().for_each(|arg| found(*arg, How::Used));
            found(*error, How::First);
            into.iter().for_each(|into| found(*into, How::First));
        }

        Step::Choose { on, .. } => found(*on, How::Used),
        Step::Open { on, parts, .. } => {
            found(*on, How::Used);
            parts.iter().flatten().for_each(|part| found(*part, How::First));
        }
        Step::Catch { handlers, .. } => {
            handlers.iter().for_each(|one| found(one.into, How::First));
        }
        Step::Leave { with, .. } => with.iter().for_each(|with| found(*with, How::Used)),
        Step::Loop { .. } | Step::Scope { .. } | Step::Rust(_) => {}
    }
}

/// The slots on the way to a place.
fn in_place(place: &Place, found: &mut dyn FnMut(Slot, How)) {
    let how = if place.path.is_empty() { How::Assigned } else { How::Used };
    found(place.root, how);
    for link in &place.path {
        if let Link::Item(at) | Link::Key(at) = link {
            found(*at, How::Used);
        }
    }
}
