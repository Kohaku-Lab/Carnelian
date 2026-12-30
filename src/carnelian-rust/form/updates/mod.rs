//! A read and write that can share one lookup, or a string that can grow where it is.

mod finding;
mod writing;

pub use finding::Updates;
