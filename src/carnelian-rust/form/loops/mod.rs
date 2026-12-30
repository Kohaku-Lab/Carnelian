//! Loops as somebody would write them in Rust.
//!
//! - `lists`: a list that stays as it is gives its items itself, instead of one for each number
//! - `heads`: what a loop asks first stands in its head

mod heads;
mod lists;

pub use heads::heads;
pub use lists::Lists;
