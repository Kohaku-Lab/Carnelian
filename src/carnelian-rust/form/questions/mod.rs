//! Calls that may fail, with `?` where the error goes to the caller.
//!
//! - `apart`: the names that a line may do without
//! - `known`: what the names of a function mean for that
//! - `closing`: what goes away by itself where the function ends
//! - `texts`: which calls give a text of their own
//! - `asking`: a `match` that only hands the error on becomes `?`, behind `map_err` if it makes another one

mod apart;
mod asking;
mod closing;
mod known;
mod texts;

pub use apart::temporary;
pub use asking::{asking, handing};
pub use closing::closing;
pub use known::{quiet, Known};
pub use texts::{agree, Texts};
