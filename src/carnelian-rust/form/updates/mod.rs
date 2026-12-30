//! A read and write that can share one lookup, or a string that can grow where it is.

mod entries;
mod finding;
mod letters;
mod pieces;
mod writing;

pub use finding::Updates;
