//! Which thread handles are only moved, joined or discarded in the creating function.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::Uses;
use crate::program::RustName;
use crate::steps::{Body, Does, Line, Slot, Step};

/// A handle may be renamed without exposing its payload type.
fn transfer(step: &Step) -> Option<(Slot, Slot)> {
    match step {
        Step::Name { into, place } if place.path.is_empty() => Some((place.root, *into)),
        Step::Put { place, from } if place.path.is_empty() => Some((*from, place.root)),
        Step::Call { into: Some(into), does: Does::HandsOver, args } => Some((args[0], *into)),
        _ => None,
    }
}

/// A local consumer of a handle, not a call with a public argument or return type.
fn local(step: &Step) -> bool {
    match step {
        Step::Call { does: Does::LetGo, .. } => true,
        Step::Call { does: Does::Crate(call), .. } => {
            matches!(&call.name, RustName::Path(path) if path == "std::mem::drop")
        }
        Step::Try { does: Does::Crate(call), .. } => {
            matches!(&call.name, RustName::Method(name) if name == "join")
        }
        _ => false,
    }
}

/// Any use outside this function requires the ordinary type at every source of that handle.
pub(super) fn exposed(body: &Body, lines: &[&Line]) -> BTreeSet<Slot> {
    let mut sources = BTreeMap::<Slot, Vec<Slot>>::new();
    let mut work = Vec::new();
    for line in lines {
        if let Some((from, into)) = transfer(&line.step) {
            sources.entry(into).or_default().push(from);
        } else if !local(&line.step) {
            let uses = Uses::of(body, &line.step);
            work.extend(uses.wants.into_iter().map(|(slot, _)| slot));
        }
    }

    let mut outside = BTreeSet::new();
    while let Some(slot) = work.pop() {
        if outside.insert(slot) {
            if let Some(given) = sources.get(&slot) {
                work.extend(given);
            }
        }
    }
    outside
}
