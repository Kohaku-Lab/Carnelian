//! Names for what stands right inside of something else, and what is changed by them.
//!
//! - `fixed`: what stands right in an enum, which never changes
//! - `places`: one name for places of two kinds

pub mod fixed;
pub mod places;

use std::collections::BTreeMap;

use crate::contracts::Use;
use crate::homes::choosing::Uses;
use crate::homes::Want;
use crate::steps::{Body, Kind as Holds, Line, Slot, Step};

/// Does something for each of these lines and all below them.
pub fn each<'a>(lines: &'a [Line], does: &mut impl FnMut(&'a Line)) {
    for line in lines {
        does(line);
        line.step.below().into_iter().for_each(|below| each(below, does));
    }
}

/// Lets each other name for a thing, and for what stands right in it, have what is known of the thing.
fn follows<T: Clone>(body: &Body, step: &Step, known: &mut BTreeMap<Slot, T>) {
    let (into, from) = match step {
        // What was known not to be `None` is still the same thing.
        Step::Open { on, parts, .. } => {
            let Some(from) = known.get(on).cloned() else { return };
            parts.iter().flatten().for_each(|slot| drop(known.insert(*slot, from.clone())));
            return;
        }

        Step::Name { into, place } => (*into, vec![place.root]),
        Step::Put { place, from } if place.path.is_empty() => (place.root, vec![*from]),
        Step::Call { into: Some(into), args, .. } => (*into, args.clone()),
        Step::Try { into: Some(into), args, .. } => (*into, args.clone()),
        _ => return,
    };

    // Another name for all of it is there as well, also one that had something of its own before.
    let is_same = match step {
        Step::Name { place, .. } | Step::Put { place, .. } => place.path.is_empty(),
        _ => false,
    };
    let kept = &body.slots[into];
    let is_there = is_same || kept.is_part || kept.kind == Holds::Walk;
    if let Some(from) = from.iter().find_map(|slot| known.get(slot)).filter(|_| is_there) {
        known.insert(into, from.clone());
    }
}

/// The slots whose things a step changes, where they are.
fn changes(body: &Body, step: &Step) -> Vec<Slot> {
    let by_call = match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
            does.changes().iter().map(|at| args[*at]).collect()
        }
        Step::Put { place, .. } if !place.path.is_empty() => vec![place.root],
        _ => Vec::new(),
    };
    let wants = Uses::of(body, step).wants.into_iter();
    let changed = wants.filter(|(_, want)| matches!(want, Want::Use(Use::Change)));
    let all = by_call.into_iter().chain(changed.map(|(slot, _)| slot));
    // To go on to the next item changes only the walk.
    all.filter(|slot| body.slots[*slot].kind != Holds::Walk).collect()
}
