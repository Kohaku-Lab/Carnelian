//! Names that are there for a while only, and values that have to be there before a line begins.

use std::collections::{HashMap, HashSet};

use crate::contracts::Use;
use crate::form::plain::Plain;
use crate::homes::{Home, Homes, Layer, Uses, Want};
use crate::steps::{Body, Does, Line, Slot, Step};

/// What each line of a function does, by the slot that it gives a value.
type Fills<'a> = HashMap<Slot, Vec<&'a Step>>;

/// The names that no program says, and that a line may do without.
pub fn temporary(plain: &Plain) -> HashSet<String> {
    let apart = apart(plain.body, plain.homes);
    let slots = plain.body.slots.iter().enumerate();
    let slots = slots.filter(|(slot, kept)| kept.name.is_none() && !apart.contains(slot));
    let names = slots.map(|(slot, _)| plain.names.of(slot).to_owned());
    names.chain(plain.temporary.iter().cloned()).collect()
}

/// The values that are read through a borrow of a part, for a line that changes the whole. In `d["b"] = [row[0]]`
/// a name `row` for what stands in `d` is over before `d` changes.
fn apart(body: &Body, homes: &Homes) -> HashSet<Slot> {
    let is_part =
        |slot: usize| body.slots[slot].is_part && homes.kinds[slot] == Home::Change(Layer::Data);
    if !(0..body.slots.len()).any(is_part) {
        return HashSet::new();
    }

    let mut steps = Vec::new();
    collect(&body.lines, &mut steps);
    let mut fills = Fills::new();
    for step in &steps {
        for (into, _) in Uses::of(body, step).fills {
            fills.entry(into).or_default().push(*step);
        }
    }

    let mut found = HashSet::new();
    for step in &steps {
        let wants = Uses::of(body, step).wants;
        for (whole, _) in wants.iter().filter(|(_, want)| *want == Want::Use(Use::Change)) {
            let leads = |slot: Slot| is_part(slot) && comes_from(&fills, slot, *whole);
            let others = wants.iter().map(|(slot, _)| *slot).filter(|slot| slot != whole);

            if body.slots[*whole].kind == crate::steps::Kind::Projected {
                found.extend(others);
            } else {
                found.extend(reads(body, &fills, &leads, others.collect()));
            }
        }
    }
    found
}

/// All steps, with those of the blocks.
fn collect<'a>(lines: &'a [Line], steps: &mut Vec<&'a Step>) {
    for line in lines {
        steps.push(&line.step);
        line.step.below().into_iter().for_each(|below| collect(below, steps));
    }
}

/// Whether a slot is a name for something in `whole`.
fn comes_from(fills: &Fills, slot: Slot, whole: Slot) -> bool {
    let mut seen = HashSet::new();
    let mut open = vec![slot];

    while let Some(slot) = open.pop() {
        if !seen.insert(slot) {
            continue;
        }

        for step in fills.get(&slot).into_iter().flatten() {
            match step {
                Step::Name { place, .. } => open.push(place.root),
                Step::Call { does: Does::Holds, args, .. } => open.push(args[0]),
                _ => {}
            }
        }

        if open.contains(&whole) {
            return true;
        }
    }
    false
}

/// The values without a name among `open`, and among all that they are made of, that are read from a slot which
/// `leads` there.
fn reads(
    body: &Body,
    fills: &Fills,
    leads: &dyn Fn(Slot) -> bool,
    mut open: Vec<Slot>,
) -> Vec<Slot> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();

    while let Some(slot) = open.pop() {
        if body.slots[slot].name.is_some() || !seen.insert(slot) {
            continue;
        }
        let steps = fills.get(&slot).into_iter().flatten();
        let wants = steps.flat_map(|step| Uses::of(body, step).wants).map(|(from, _)| from);
        let wants: Vec<Slot> = wants.collect();

        match wants.iter().any(|from| leads(*from)) {
            true => found.push(slot),
            false => open.extend(wants),
        }
    }
    found
}
