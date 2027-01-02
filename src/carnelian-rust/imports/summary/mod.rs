//! What a crate offers as a short text, one thing on each line.
//!
//! `standard.txt` is that of the standard library, whose source is not on every machine. `docs/internals/crates.md`
//! says how it is made.

mod callbacks;
mod indexing;
mod primitives;
mod reader;
mod writer;

pub(super) use indexing::standard;
pub use primitives::{primitive, PointerBytes, Primitive};
pub use reader::read;
pub use writer::write;

/// What Rust brings along.
pub const STANDARD: &str = include_str!("standard.txt");
