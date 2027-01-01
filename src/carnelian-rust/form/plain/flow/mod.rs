//! Steps with lines of their own, and the ways out of them.
//!
//! - `lines`: blocks, loops, scopes and choices
//! - `leaving`: the ways out, past everything that runs on the way
//! - `failing`: calls that may fail, and `try`
//! - `errors`: one of several errors as another function has them
//! - `opening`: values that are taken apart
//! - `closures`: functions as values
//! - `closing`: scopes that are closed once for all the ways out of them
//! - `sources`: what a loop asks for what it goes through

pub(in crate::form::plain) mod closing;
mod closures;
mod errors;
mod failing;
mod leaving;
mod lines;
mod opening;
mod sources;

pub(super) use closures::suspends;
pub use errors::{Payloads, Raises};
pub use leaving::Frame;
