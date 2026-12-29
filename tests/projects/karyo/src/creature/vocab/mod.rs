//! The names that the parts have in common.

include!(concat!(env!("OUT_DIR"), "/creature/vocab/carnelian.rs"));

pub use turns::{CallEnd, EventKind, When};

/// Number of a call while the program runs.
pub type CallNo = u64;
