//! The kinds of a function, decided until they hold.
//!
//! - `kinds`: which kind each slot is, and when a guess has to go back
//! - `going`: how a slot goes to each line that uses it

mod going;
mod kinds;

pub use kinds::Deciding;
