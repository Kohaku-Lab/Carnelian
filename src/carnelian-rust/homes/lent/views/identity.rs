//! Identity belongs to a shared handle, not to a borrow of its contents or to a storage location.

use std::collections::BTreeSet;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::parts::each;
use crate::homes::Summaries;
use crate::program::Comparison;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step};

/// The arguments that a comparison needs, directly or through another function.
fn requested(step: &Step, summaries: &Summaries, slots: &mut BTreeSet<Slot>) {
    let (Step::Call { does, args, .. } | Step::Try { does, args, .. }) = step else { return };
    match does.itself() {
        Does::Compare(Comparison::Is | Comparison::IsNot) => slots.extend(args),
        Does::Function { .. } | Does::Method { .. } | Does::Static { .. } => {
            if let Some(summary) = does.name().and_then(|name| summaries.get(&name)) {
                slots.extend(summary.identities.iter().filter_map(|at| args.get(*at)));
            }
        }
        _ => {}
    }
}

/// Follow names of the same value, but not a field or an item: that has its own storage.
fn sources(body: &Body, slots: &mut BTreeSet<Slot>) {
    let mut count = 0;
    while slots.len() != count {
        count = slots.len();
        each(&body.lines, &mut |line| {
            if let Some((into, from)) = alias(&line.step) {
                if slots.contains(&into) {
                    slots.insert(from);
                }
            }
        });
    }
}

/// The destination and source of a step that gives the same object another name.
fn alias(step: &Step) -> Option<(Slot, Slot)> {
    match step {
        Step::Name { into, place } if matches!(place.path.as_slice(), [] | [Link::Known]) => {
            Some((*into, place.root))
        }
        Step::Put { place, from } if place.path.is_empty() => Some((place.root, *from)),
        Step::Make { into, what: Make::Some(from) } => Some((*into, *from)),
        Step::Call { into: Some(into), does: Does::Holds | Does::As, args } => {
            Some((*into, args[0]))
        }
        _ => None,
    }
}

/// A caller must supply shared handles for these parameters, including a method's receiver.
pub fn identities(body: &Body, summaries: &Summaries) -> BTreeSet<Slot> {
    let mut slots = BTreeSet::new();
    each(&body.lines, &mut |line| requested(&line.step, summaries, &mut slots));
    sources(body, &mut slots);
    slots.retain(|slot| body.slots[*slot].given.is_some());
    slots
}

/// An absence test is a different operation. It never needs an object's identity.
pub(super) fn wrong(body: &Body, line: &Line, summaries: &Summaries) -> Option<Diagnostic> {
    let mut slots = BTreeSet::new();
    requested(&line.step, summaries, &mut slots);
    sources(body, &mut slots);
    let (word, message) = slots.into_iter().find_map(|slot| {
        let one = &body.slots[slot];
        if one.is_part || one.is_own && one.given.is_some() {
            Some(("own", "an `own` value has only one owner, so it has no shared identity"))
        } else if one.is_view && one.given.is_some() {
            Some((
                "view",
                "a `view` borrows the contents without knowing which object they belong to",
            ))
        } else {
            None
        }
    })?;
    let wrong = Diagnostic::new(Kind::Type, line.span, message);
    Some(
        wrong
            .or("compare the contents", "==")
            .or("compare shared objects", format!("leave out `{word}`")),
    )
}
