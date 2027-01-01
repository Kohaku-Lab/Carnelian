//! What a program takes from Rust crates: names, types and calls, and what looks into what.

mod associated;
mod calls;
mod copies;
mod generics;
mod lending;
mod names;
mod projections;
mod traits;
mod types;

pub use calls::{traits_said, Called, ListOrigins, Work, Written};
pub use names::Taken;
pub use traits::CLONE;
