//! Where each slot is needed: which ones are the same variable, and in which block each begins.

use std::collections::{HashMap, HashSet};

use crate::lower::stepped::flow::repeats::repeated;
use crate::steps::{Body, Line, Link, Make, Place, Slot, Step};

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
    /// Unnamed pointers read just once in the block that made them.
    pub movable: HashSet<Slot>,
}

impl Slots {
    /// Looks through the steps of a function.
    pub fn new(body: &Body) -> Self {
        let mut all: Vec<Vec<Seen>> = vec![Vec::new(); body.slots.len()];
        look(&body.lines, &mut Vec::new(), false, &mut |slot, seen| all[slot].push(seen));

        let mut slots = Slots { same: same(body, &all), ..Slots::default() };
        let mut joined: Vec<Vec<Seen>> = vec![Vec::new(); body.slots.len()];
        for (slot, seen) in all.into_iter().enumerate() {
            let is_line =
                |one: &Seen| one.other.is_none_or(|other| slots.same[other] != slots.same[slot]);
            joined[slots.same[slot]].extend(seen.into_iter().filter(is_line));
        }

        for (slot, seen) in joined.into_iter().enumerate() {
            let kept = &body.slots[slot];
            let once = matches!(seen.as_slice(), [first, last] if first.how == How::First
                && last.how == How::Used && first.around == last.around);
            if once && kept.name.is_none() && crate::lower::stepped::is_pointer(kept) {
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
        if !overwritten && seen.iter().any(|one| one.how == How::Used) {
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
        let first_line = |one: &Seen| one.lines_in(home.len());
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

impl Seen {
    /// The line of the block at this depth in which it stands. Deeper ones do not say theirs.
    fn lines_in(&self, depth: usize) -> usize {
        match self.around.len() == depth {
            true => self.at,
            false => 0,
        }
    }
}

/// The slot that each one is the same variable as: one that only names all of another, where neither ever
/// gets another value.
fn same(body: &Body, all: &[Vec<Seen>]) -> Vec<Slot> {
    let count = |slot: Slot, how: How| all[slot].iter().filter(|one| one.how == how).count();
    let is_steady = |slot: Slot| count(slot, How::Again) == 0 && count(slot, How::First) <= 1;

    let mut same: Vec<Slot> = (0..body.slots.len()).collect();
    names(&body.lines, &mut |into, from| {
        let from = same[from];
        if !is_steady(into) || !is_steady(from) || body.slots[into].given.is_some() {
            return;
        }

        // Two distinct names for a shared object keep two pointers.
        let has_name =
            |slot: Slot| body.slots[slot].name.as_ref().is_some_and(|name| !name.contains('.'));
        if has_name(from) && has_name(into) && crate::lower::stepped::is_pointer(&body.slots[from])
        {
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
            in_make(what, found);
            found(*into, How::First);
        }

        Step::Name { into, place } => {
            in_place(place, found);
            found(*into, How::First);
        }
        Step::Put { place, from } => {
            found(*from, How::Used);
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

/// The slots that something new is made of.
fn in_make(what: &Make, found: &mut dyn FnMut(Slot, How)) {
    match what {
        Make::Some(one) => found(*one, How::Used),
        Make::Tuple(all) | Make::List(all) | Make::Set(all) => {
            all.iter().for_each(|one| found(*one, How::Used));
        }

        Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => {
            all.iter().for_each(|one| found(*one, How::Used));
        }
        Make::Dict(entries) => entries.iter().for_each(|(key, value)| {
            found(*key, How::Used);
            found(*value, How::Used);
        }),
        _ => {}
    }
}

/// The slots on the way to a place.
fn in_place(place: &Place, found: &mut dyn FnMut(Slot, How)) {
    found(place.root, How::Used);
    for link in &place.path {
        if let Link::Item(at) | Link::Key(at) = link {
            found(*at, How::Used);
        }
    }
}
