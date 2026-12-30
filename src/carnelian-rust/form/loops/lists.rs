//! Loops through the items of a list, by the steps that they are.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::{Home, Homes};
use crate::program::{Comparison, Op};
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step, Way};

/// The loops of a function that can ask a list for its items.
#[derive(Clone, Debug, Default)]
pub struct Lists {
    /// By the number of the loop, the list and the slot for its items.
    pub loops: BTreeMap<usize, (Slot, Slot)>,
    /// The numbers of the lines that only count.
    pub left_out: BTreeSet<usize>,
}

/// How many lines of such a loop come to the next item.
const HEAD: usize = 7;

impl Lists {
    /// Those of a function.
    pub fn new(body: &Body, homes: &Homes) -> Self {
        let mut lists = Self::default();
        lists.collect(&body.lines, homes);
        lists
    }

    /// Those in a block, from the inside out.
    fn collect(&mut self, lines: &[Line], homes: &Homes) {
        for (at, line) in lines.iter().enumerate() {
            line.step.below().into_iter().for_each(|below| self.collect(below, homes));
            let Step::Loop { way, body } = &line.step else { continue };
            let Some((list, number, item)) = head(body, *way) else { continue };

            // The number begins right before the loop, and only the loop counts with it.
            let Some([first, second]) = lines[..at].last_chunk::<2>() else { continue };
            let begins = starts(&first.step, &second.step, number);
            let is_quiet = homes.quiet.contains(&(line.number, list));
            let fits = !matches!(homes.kinds[item], Home::Change(_) | Home::Item | Home::Own);

            let rest = &body[HEAD..];
            let is_free = !rest.iter().any(|line| self.names(line, list) || uses(line, number));
            if begins && is_quiet && fits && is_free {
                self.loops.insert(line.number, (list, item));
                let counts = [first, second].into_iter().chain(&body[..HEAD]);
                self.left_out.extend(counts.map(|line| line.number));
            }
        }
    }

    /// Whether a line, or one below it, gives a name to something in this list. It would have to be open then.
    fn names(&self, line: &Line, list: Slot) -> bool {
        let is_name = matches!(&line.step, Step::Name { place, .. } if place.root == list && !place.path.is_empty());
        let mut below = line.step.below().into_iter().flatten();
        (is_name && !self.left_out.contains(&line.number))
            || below.any(|line| self.names(line, list))
    }
}

/// The list, the number of the next item, and the slot for the item, if a loop begins like that.
fn head(body: &[Line], way: usize) -> Option<(Slot, Slot, Slot)> {
    let [count, less, unless, name, one, add, put] = body.first_chunk::<HEAD>()?;

    let Step::Call { into: Some(many), does: Does::Count, args } = &count.step else { return None };
    let list = *args.first()?;
    let Step::Call { into: Some(is_there), does: Does::Compare(Comparison::Less), args } =
        &less.step
    else {
        return None;
    };
    let number = *args.first()?;
    let goes_on = args[1] == *many && leaves(&unless.step, *is_there, way);

    let Step::Name { into: item, place } = &name.step else { return None };
    let is_item =
        place.root == list && matches!(place.path.as_slice(), [Link::Item(at)] if *at == number);

    let Step::Make { into: step, what: Make::Int(1) } = &one.step else { return None };
    let Step::Call { into: Some(next), does: Does::Compute(Op::Add), args } = &add.step else {
        return None;
    };
    let is_next = *args == [number, *step];
    let Step::Put { place, from } = &put.step else { return None };
    let is_put = place.root == number && place.path.is_empty() && from == next;

    (goes_on && is_item && is_next && is_put).then_some((list, number, *item))
}

/// Whether a line goes behind the loop where `on` does not hold, and nothing else.
fn leaves(step: &Step, on: Slot, way: usize) -> bool {
    let Step::Choose { on: one, yes, no } = step else { return false };
    let is_end = |line: &Line| matches!(line.step, Step::Leave { to: Way::Behind(to), with: None } if to == way);
    *one == on && yes.is_empty() && matches!(no.as_slice(), [line] if is_end(line))
}

/// Whether two lines let a number begin at 0.
fn starts(first: &Step, second: &Step, number: Slot) -> bool {
    let Step::Make { into: zero, what: Make::Int(0) } = first else { return false };
    matches!(second, Step::Name { into, place } if *into == number && place.root == *zero && place.path.is_empty())
}

/// Whether a line, or one below it, uses a slot.
fn uses(line: &Line, slot: Slot) -> bool {
    line.step.slots().contains(&slot)
        || line.step.below().into_iter().flatten().any(|line| uses(line, slot))
}
