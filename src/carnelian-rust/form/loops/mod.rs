//! Loops as somebody would write them in Rust.
//!
//! - `sources`: what stays as it is gives its parts itself, instead of one for each number
//! - `steps`: what such loops look like before
//! - `heads`: what a loop asks first stands in its head

mod changing;
mod heads;
mod sources;
mod steps;

pub use heads::heads;
pub use sources::{Source, Sources};
