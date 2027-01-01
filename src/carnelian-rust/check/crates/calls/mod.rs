//! Calls of functions and methods of crates.

mod calling;
mod fields;
mod finding;
mod forms;
mod given;
mod iterators;
mod parallel;
mod parts;
mod registration;

pub use calling::only_lent;
pub use finding::{traits_said, Called, Written};
pub use parallel::ListOrigins;
pub use registration::Work;
