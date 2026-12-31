//! Calls that may fail, with `?` where the error goes to the caller.
//!
//! - `known`: what the names of a function mean for that
//! - `closing`: what goes away by itself where the function ends
//! - `asking`: a `match` that only hands the error on becomes `?`, behind `map_err` if it makes another one

mod asking;
mod closing;
mod exits;
mod known;

pub use asking::{asking, handing};
pub use closing::closing;
pub use exits::Exits;
pub use known::{quiet, Known};
