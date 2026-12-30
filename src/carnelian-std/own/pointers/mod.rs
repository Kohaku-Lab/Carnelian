//! Pointers to things with parts, by the same names for one thread and for all threads of Python.

pub mod plain;
#[cfg(feature = "python")]
pub mod python;
