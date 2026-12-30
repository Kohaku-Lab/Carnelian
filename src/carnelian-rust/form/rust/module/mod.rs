//! A whole file of Rust, and what it copies.

mod copies;
mod detached;
mod file;

pub use copies::{Copy, Scan, Why};
pub use detached::{Detached, Entry, EntryParam, Failure};
pub use file::{Module, Pointers, Standard};
