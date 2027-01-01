//! What a function only borrows from its caller.
//!
//! - `cells`: lists that a function takes with pointers in them or without
//! - `guests`: what is lent and knows of the names for its parts
//! - `holding`: which objects somebody has afterwards, by what a step does
//! - `parts`: names for what stands right inside of something else
//! - `saying`: what a program writes for something inside of something else
//! - `views`: what the first line says is only lent, and has to stay with its owner
//! - `showing`: what cannot be written as text or compared where it stands
//! - `staying`: which other parameters stay with the caller, too
//! - `twice`: one thing that a call gets twice
//! - `waiting`: what is lent to a function that waits

mod cells;
mod guests;
mod holding;
mod parts;
mod saying;
mod showing;
mod staying;
mod twice;
mod views;
mod waiting;

pub use cells::cells;
pub use guests::guests;
pub use holding::doubles;
pub use parts::fixed::Fixed;
pub use showing::keeps_when_equal;
pub use staying::{lends, Lends};
pub use views::identity::identities;
pub use views::walks::choose as choose_walks;

use crate::diagnostics::Diagnostic;
use crate::homes::lent::parts::{fixed, places};
use crate::homes::{Reach, Summaries};
use crate::program::Program;
use crate::steps::Body;

/// For each function, what stands right in an enum, and everything that would change there.
pub fn fixed(program: &Program, bodies: &[(String, Body)]) -> (Vec<Fixed>, Vec<Diagnostic>) {
    let all: Vec<Fixed> = bodies.iter().map(|(_, body)| fixed::fixed(program, body)).collect();
    let changed = bodies.iter().zip(&all).flat_map(|((_, body), one)| fixed::changed(body, one));
    let changed = changed.collect();
    (all, changed)
}

/// Everything that does not leave with its owner what is only lent.
pub fn wrong(
    program: &Program,
    fixed: &[Fixed],
    bodies: &[(String, Body)],
    reach: &Reach,
    summaries: &Summaries,
    lends: &Lends,
) -> Vec<Diagnostic> {
    let pairs = bodies.iter().zip(fixed);
    let views = pairs.flat_map(|((_, body), one)| views::kept(body, lends, one, summaries));
    let twice = bodies.iter().flat_map(|(_, body)| twice::twice(body, reach, summaries));
    let mixed = places::mixed(program, bodies, reach, lends);
    let shown = bodies.iter().flat_map(|(_, body)| showing::kept(program, body, lends));
    let originals = views::originals::wrong(program, bodies, reach, summaries);

    views
        .chain(twice)
        .chain(mixed)
        .chain(shown)
        .chain(originals)
        .chain(waiting::waits(bodies, reach, summaries))
        .collect()
}
