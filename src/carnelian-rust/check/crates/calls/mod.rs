//! Calls of functions and methods of crates.

mod calling;
mod finding;
mod given;

pub use calling::only_lent;
pub use finding::{traits_said, Called, Written};
