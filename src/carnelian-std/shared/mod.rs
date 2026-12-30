//! Pointers to objects that several names hold, in two kinds that are used alike.
//!
//! - `plain`: for one thread, with nothing to check
//! - `python`: for objects that Python has, too, and so all of its threads

pub mod plain;
#[cfg(feature = "python")]
pub mod python;
