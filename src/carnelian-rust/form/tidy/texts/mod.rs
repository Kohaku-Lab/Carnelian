//! Texts that stand right in the template that says them.
//!
//! - `once`: a text that is there is not made again
//! - `filling`: what stands in the holes of a template
//! - `waiting`: which values may be read after the others of their line

mod filling;
mod once;
mod waiting;

pub use once::texts;
