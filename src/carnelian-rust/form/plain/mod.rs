//! A plain way to write every step: a line for each, and a variable for each value. How a thing is had was
//! decided before, by `homes`, and nothing here decides it again.
//!
//! - `writer`: a function while its steps become Rust
//! - `variables`: what each slot is called, where it begins, and whether it needs `mut`
//! - `flow`: steps with lines of their own, and the ways out of them
//! - `single`: steps without lines of their own
//! - `together`: calls that run at the same time, and the cancellation of them
//! - `places`: where a stop says that it was
//! - `copies`: what the lines copy, for `carnelian explain`
//! - `reasons`: why they have to

mod copies;
mod flow;
mod places;
mod reasons;
mod single;
mod together;
mod variables;
mod writer;

pub use copies::{count, still_there};
pub use places::Places;
pub use writer::Plain;
