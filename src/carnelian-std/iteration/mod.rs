//! Synchronous iterators that pause at a `yield` and resume on demand.

mod handle;
mod pause;

pub use handle::{Iter, PlainIter};
pub use pause::Output;
