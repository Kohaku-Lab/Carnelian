//! Program to steps: what a function does, one thing after the other. Nothing here knows Rust, and
//! nothing behind here knows how the program was written.
//!
//! - `step`: what a step is, `place` where something stands, and `below` what is inside of a step
//! - `writer`: writes them in order, and numbers what they keep
//! - `values`: a step for each part of a value, from left to right
//! - `statements`: lines, and the ways out of them
//! - `closures`: what a function in another one sees of it
//! - `done`: where a name for a part of something is not needed any more
//! - `text`: steps as text, to read and to compare

mod below;
mod closures;
mod delivery;
mod done;
mod place;
mod statements;
mod step;
mod text;
mod values;
mod writer;

pub use below::{ends, goes_to, param_of, row_failures};
pub use place::{LentBy, Link, Place, Seen, Shape};
pub use statements::cancellable;
pub use step::{Body, Caught, Does, Kept, Kind, Line, Make, Slot, Step, Way};
pub(crate) use text::numbered;
pub use text::{text, text_with};
pub use values::gives_own;
pub use writer::{for_views, steps, Missing};

/// The steps of a function or the expressions that have no steps yet.
pub(crate) fn describe(one: &crate::program::Function, file: &crate::source::SourceFile) -> String {
    match steps(one) {
        Ok(body) => text(&body),
        Err(missing) => missing
            .iter()
            .map(|one| {
                format!("missing {}: {}\n", one.what, &file.text[one.span.start..one.span.end])
            })
            .collect(),
    }
}
