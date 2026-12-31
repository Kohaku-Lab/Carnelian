//! What a function only borrows from its caller.
//!
//! - `cells`: lists that a function takes with pointers in them or without
//! - `fixed`: what stands right in an enum, which never changes
//! - `guests`: what is lent and knows of the names for its parts
//! - `holding`: which objects somebody has afterwards, by what a step does
//! - `saying`: what a program writes for something inside of something else
//! - `views`: what the first line says is only lent, and has to stay with its owner
//! - `staying`: which other parameters stay with the caller, too
//! - `twice`: one thing that a call gets twice
//! - `waiting`: what is lent to a function that waits

mod cells;
mod fixed;
mod guests;
mod holding;
mod saying;
mod staying;
mod twice;
mod views;
mod waiting;

pub use cells::cells;
pub use fixed::Fixed;
pub use guests::guests;
pub use holding::doubles;
pub use staying::{lends, Lends};

use crate::diagnostics::Diagnostic;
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
    fixed: &[Fixed],
    bodies: &[(String, Body)],
    reach: &Reach,
    summaries: &Summaries,
    lends: &Lends,
) -> Vec<Diagnostic> {
    let views = bodies.iter().zip(fixed).flat_map(|((_, body), one)| views::kept(body, lends, one));
    let twice = bodies.iter().flat_map(|(_, body)| twice::twice(body, reach, summaries));
    views.chain(twice).chain(waiting::waits(bodies, reach, summaries)).collect()
}
