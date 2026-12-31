//! The kinds of a function, decided until they hold.
//!
//! - `kinds`: which kind each slot is, and when a guess has to go back
//! - `going`: how a slot goes to each line that uses it
//! - `lasting`: whether a borrow is still needed at a line

mod going;
mod kinds;
mod lasting;

pub use kinds::Deciding;
