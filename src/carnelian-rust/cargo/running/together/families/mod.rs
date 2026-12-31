//! What the files of a project ask of classes that others are a kind of.
//!
//! - `kinds`: which classes these are, and what that asks of their pointers
//! - `asks`: which of their objects are shown, compared or written, and which cannot be
//! - `records`: which classes are read and written as records

mod asks;
mod kinds;
mod records;

pub use asks::Asks;
pub use kinds::Families;
pub use records::{place, Records};
