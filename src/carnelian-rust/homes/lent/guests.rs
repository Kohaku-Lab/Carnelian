//! Things that are only lent, and that still know of the names for what stands in them.

use crate::steps::{Body, Does, Line, Step};

/// For each slot, whether it is such a thing, by the `lines` of a function in their order.
pub fn guests(body: &Body, lines: &[&Line]) -> Vec<bool> {
    let mut guests = vec![false; body.slots.len()];

    for line in lines {
        match &line.step {
            Step::Call { into: Some(into), does: Does::Holds, args } => {
                guests[*into] = !body.slots[args[0]].is_own;
            }
            Step::Name { into, place } if place.path.is_empty() => {
                guests[*into] |= guests[place.root];
            }
            _ => {}
        }
    }
    guests
}
