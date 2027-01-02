//! Loops as somebody would write them in Rust.
//!
//! - `sources`: what stays as it is gives its parts itself, instead of one for each number
//! - `steps`: what such loops look like before
//! - `heads`: what a loop asks first stands in its head
//! - `walking`: loops through what may fail at each item, and loops with numbers
//! - `gathering`: loops that only fill a list are one value
//! - `consuming`: tests and reductions that need no intermediate list

mod changing;
mod consuming;
mod gathering;
mod heads;
mod slices;
mod sources;
mod steps;
mod walking;

pub use gathering::gathering;
pub use heads::heads;
pub use slices::slices;
pub use sources::{Source, Sources};
pub use walking::{once, walking};
