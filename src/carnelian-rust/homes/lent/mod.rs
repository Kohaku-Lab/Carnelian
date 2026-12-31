//! What a function only borrows from its caller.
//!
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
pub use guests::guests;
pub use holding::doubles;
pub use staying::{lends, Lends};

use crate::diagnostics::Diagnostic;
use crate::homes::{Reach, Summaries};
use crate::program::Program;
use crate::steps::Body;

/// Everything that would change right in an enum.
pub fn fixed(program: &Program, bodies: &[(String, Body)]) -> Vec<Diagnostic> {
    let changed = |(_, body): &(String, Body)| fixed::changed(body, &fixed::fixed(program, body));
    bodies.iter().flat_map(changed).collect()
}

/// Everything that does not leave with its owner what is only lent.
pub fn wrong(
    program: &Program,
    bodies: &[(String, Body)],
    reach: &Reach,
    summaries: &Summaries,
    lends: &Lends,
) -> Vec<Diagnostic> {
    let views = bodies.iter().flat_map(|(_, body)| {
        let fixed = fixed::fixed(program, body);
        views::kept(body, lends, &fixed)
    });
    let twice = bodies.iter().flat_map(|(_, body)| twice::twice(body, reach, summaries));
    views.chain(twice).chain(waiting::waits(bodies, reach, summaries)).collect()
}
