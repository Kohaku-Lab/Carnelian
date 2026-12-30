//! What the steps of a loop look like that finds its next item itself.

use crate::program::{Comparison, Op};
use crate::steps::{Does, Line, Link, Make, Seen, Shape, Slot, Step, Way};

/// The list, the number of the next item, the slot for the item, and the lines that find it, if a loop
/// begins like that.
pub fn numbers(body: &[Line], way: usize) -> Option<(Slot, Slot, Slot, &[Line])> {
    let head = body.first_chunk::<7>()?;
    let [count, less, unless, name, one, add, put] = head;

    let Step::Call { into: Some(many), does: Does::Count, args } = &count.step else { return None };
    let list = *args.first()?;
    let Step::Call { into: Some(on), does: Does::Compare(Comparison::Less), args } = &less.step
    else {
        return None;
    };
    let number = *args.first()?;
    let goes_on = args[1] == *many && leaves(&unless.step, *on, way);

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

    (goes_on && is_item && is_next && is_put).then_some((list, number, *item, head))
}

/// Whether a starting number leaves room to count the items with a Rust range.
pub fn small_start(from: i64) -> bool {
    from.unsigned_abs() <= 1 << 32
}

/// Whether two lines let a number begin at 0.
pub fn starts(lines: &[Line; 2], number: Slot) -> bool {
    let Step::Make { into: zero, what: Make::Int(0) } = lines[0].step else { return false };
    matches!(&lines[1].step, Step::Name { into, place }
        if *into == number && place.root == zero && place.path.is_empty())
}

/// What a loop asks a dict or a set for, the slot for the answer, and the one for what is in that.
pub fn entries(body: &[Line], walk: Slot, of: Slot) -> Option<(Seen, Slot, Slot)> {
    let [next, open] = body.first_chunk::<2>()?;
    let Step::Call { into: Some(maybe), does: Does::Entry(seen), args } = &next.step else {
        return None;
    };
    let Step::Open { parts, .. } = &open.step else { return None };
    let [Some(item)] = parts.as_slice() else { return None };
    (*args == [walk, of]).then_some((*seen, *maybe, *item))
}

/// The slots for a key and its value, if these lines begin with a name for each.
pub fn ends_at(lines: &[Line], pair: Slot) -> Option<Vec<Slot>> {
    let part = |(at, line): (usize, &Line)| match &line.step {
        Step::Name { into, place }
            if place.root == pair
                && matches!(place.path.as_slice(), [Link::Part(one)] if *one == at) =>
        {
            Some(*into)
        }
        _ => None,
    };
    lines.first_chunk::<2>()?.iter().enumerate().map(part).collect()
}

/// Whether a line goes behind the loop where `on` does not hold, and does nothing else.
fn leaves(step: &Step, on: Slot, way: usize) -> bool {
    let Step::Choose { on: one, yes, no } = step else { return false };
    *one == on && yes.is_empty() && is_end(no, way)
}

/// Whether a line goes behind the loop where there is nothing in `on`, and does nothing else.
pub fn leaves_none(step: &Step, on: Slot, way: usize) -> bool {
    matches!(step, Step::Open { on: one, shape: Shape::Some, no, .. } if *one == on && is_end(no, way))
}

/// Whether these lines only go behind the loop.
fn is_end(lines: &[Line], way: usize) -> bool {
    matches!(lines, [Line { step: Step::Leave { to: Way::Behind(to), with: None }, .. }] if *to == way)
}

/// Whether a line, or one below it, uses a slot.
pub fn uses(line: &Line, slot: Slot) -> bool {
    line.step.slots().contains(&slot)
        || line.step.below().into_iter().flatten().any(|line| uses(line, slot))
}
