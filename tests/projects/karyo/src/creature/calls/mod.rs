//! The calls of a model: which runs when, who waits for whom, and that each is answered once.

#[cfg(test)]
mod tests;

include!(concat!(env!("OUT_DIR"), "/creature/calls/carnelian.rs"));

pub use order::{Call, Calls, Stage, Started, WaitedBy};
