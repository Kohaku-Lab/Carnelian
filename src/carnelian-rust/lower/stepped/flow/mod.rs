//! Where the lines of a function go, and where its variables begin.
//!
//! - `slots`: which slots are the same variable, and where each begins
//! - `seen`: where the steps name each slot
//! - `repeats`: variables that get a value again
//! - `lines`: steps that have lines of their own, and the ways out of them
//! - `failing`: errors, and how they come to an `except`

mod failing;
mod lines;
mod repeats;
mod seen;
mod slots;

pub use lines::{ends, Frame};
pub use seen::below;
pub use slots::Slots;
