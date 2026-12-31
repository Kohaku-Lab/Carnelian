//! Steps with lines of their own, and the ways out of them.
//!
//! - `lines`: blocks, loops, scopes and choices
//! - `leaving`: the ways out, past everything that runs on the way
//! - `failing`: calls that may fail, and `try`
//! - `errors`: one of several errors as another function has them
//! - `opening`: values that are taken apart
//! - `closures`: functions as values

mod closures;
pub(in crate::form::plain) mod earlier;
mod errors;
mod failing;
mod leaving;
mod lines;
mod opening;
mod sources;

pub(super) use closures::suspends;
pub use errors::Raises;
pub use leaving::Frame;
