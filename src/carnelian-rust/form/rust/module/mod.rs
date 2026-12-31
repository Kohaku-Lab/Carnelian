//! A whole file of Rust, and what it copies.

mod copies;
mod detached;
mod file;

pub use copies::{Copy, Scan, Why};
pub use detached::{Detached, Entry, EntryParam, Failure};
pub use file::{Module, Pointers, Standard};

/// What a copy of an object has to wait for.
#[derive(Clone, Debug, Default)]
pub struct Rounds {
    /// The fields that may lead back to the object, if any do.
    pub fields: Vec<String>,
    /// Whether a table with objects as keys stands right in it.
    pub owns_keys: bool,
}
