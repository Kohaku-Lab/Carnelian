//! How each thing of a function is had. What the program says holds. Where it says nothing, a thing is
//! borrowed or stands by itself if every way through the function shows that nobody could tell, and is
//! behind a pointer otherwise.
//!
//! - `graph`: every way through the steps
//! - `ranges`: the lines for which something is borrowed
//! - `uses`: what a line does with each slot
//! - `touching`: what a line may do to what others borrow, and what nobody else has yet
//! - `borrowing`: how long each borrow lasts, and whether what it leads to stays
//! - `edits`: looks and writes that one exclusive borrow could cover
//! - `guesses`: what costs least for each slot to begin with, and what becomes of that where it does not hold
//! - `deciding`: the kinds, by all of these

mod borrowing;
mod deciding;
mod edits;
mod graph;
mod guesses;
mod ranges;
mod touching;
mod uses;

use crate::contracts::{settle, Effects};
use crate::homes::held::{Homes, Kind, Layer};
use crate::homes::reach::Reach;
use crate::program::CellView;
use crate::source::Span;
use crate::steps::{Body, Line, Slot};

pub use graph::{backwards, Graph};
pub use touching::AllEffects;
pub use uses::{operation, From, Uses, Want};

/// What each function may do, itself and by those that it calls.
pub fn effects(bodies: &[(String, Body)], reach: &Reach) -> AllEffects {
    let of = |body: &Body| {
        let (mut effects, mut calls) = (Effects::default(), Vec::new());
        collect(body, &body.lines, reach, &mut effects, &mut calls);
        (effects, calls)
    };
    settle(bodies.iter().map(|(name, body)| (name.clone(), of(body))).collect())
}

/// What these lines and those below them do themselves, and whom they call.
fn collect(
    body: &Body,
    lines: &[Line],
    reach: &Reach,
    effects: &mut Effects,
    calls: &mut Vec<String>,
) {
    for line in lines {
        let uses = Uses::of(body, &line.step);
        let (one, name) = touching::itself(body, &line.step, &uses, reach);
        effects.joins(&one);
        calls.extend(name);

        let below = line.step.below().into_iter();
        below.for_each(|lines| collect(body, lines, reach, effects, calls));
    }
}

/// Decides how each thing of a function is had, with what the functions that it calls may do.
pub fn homes(body: &Body, reach: &Reach, all: &AllEffects) -> Homes {
    deciding::Deciding::new(body, reach, all).decide(false)
}

/// Where the plain borrows of these cells of something lent would not last, if there is such a place.
pub fn too_long(body: &Body, reach: &Reach, view: &CellView) -> Option<Span> {
    let mut deciding = deciding::Deciding::new(body, reach, &AllEffects::default());
    let is_named = |slot: &&Slot| deciding.fills[**slot].iter().all(|(_, from)| *from != From::New);
    let items: Vec<Slot> = view.items.iter().filter(is_named).copied().collect();

    for &slot in &items {
        let is_changed = view.changes.contains(&slot);
        deciding.kinds[slot] =
            if is_changed { Kind::Change(Layer::Data) } else { Kind::View(Layer::Data) };
    }
    let borrowing = borrowing::Borrowing::new(&deciding);

    let wrong = items.into_iter().find(|slot| !borrowing.stays(&deciding, *slot))?;
    let (line, _) = deciding.fills[wrong].first()?;
    Some(deciding.lines[*line].span)
}

/// The same decisions, including the places where two accesses can be one.
pub fn with_edits(body: &Body, reach: &Reach, all: &AllEffects) -> Homes {
    deciding::Deciding::new(body, reach, all).decide(true)
}
