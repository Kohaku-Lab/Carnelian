//! The names that the parts have in common.

mod pack;
#[cfg(test)]
mod tests;

include!(concat!(env!("OUT_DIR"), "/creature/vocab/carnelian.rs"));

pub use pack::{Packer, Reader, Value};
pub use turns::{CallEnd, EventKind, When};

/// Number of a call while the program runs.
pub type CallNo = u64;
