//! Pointers to objects that several names hold, in two kinds that are used alike.
//!
//! - `plain`: for one thread, with nothing to check
//! - `crossing`: the way of plain data into such objects and back
//! - `python`: for objects that Python has, too, and so all of its threads

pub mod crossing;
pub mod plain;
#[cfg(feature = "python")]
pub mod python;
