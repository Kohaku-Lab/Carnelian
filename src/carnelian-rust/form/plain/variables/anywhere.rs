//! Which variables may lead to a thing that stands right in something else.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::name_of;
use crate::program::{Function, Program};
use crate::steps::{Body, Kept, Slot};

/// For each slot, whether it is a parameter for a thing that may stand anywhere.
pub fn anywhere(
    program: &Program,
    (function, class): (&Function, Option<&str>),
    body: &Body,
) -> (Vec<bool>, BTreeMap<Slot, bool>, BTreeSet<Slot>) {
    let called = name_of(&function.name, class);

    let slots = body.slots.iter().enumerate();
    let is_it = |(slot, kept): (Slot, &Kept)| {
        let is_given = kept.given.is_some() && !kept.is_view && !kept.is_own;
        is_given && program.takes_anywhere(&called, slot, &kept.ty)
    };
    let mut anywhere: Vec<_> = slots.map(is_it).collect();

    let mut cells = BTreeMap::new();
    let mut fresh = BTreeSet::new();
    for (&at, _) in program.views.get(&called).into_iter().flatten() {
        let Some(view) = program.cell_view(&called, at) else { continue };
        fresh.extend(view.fresh.iter().copied());
        for &slot in &view.collections {
            if slot != at {
                cells.insert(slot, false);
            }
        }

        for &slot in &view.items {
            cells.insert(slot, view.changes.contains(&slot));
            anywhere[slot] = true;
        }
    }
    (anywhere, cells, fresh)
}
