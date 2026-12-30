//! Things that stand right inside of others: in a list, in a dict or in a field, without a pointer.
//!
//! - `at`: where a thing is, whether that is behind a pointer or inside of something else
//! - `root`: a pointer to something with such parts, which knows the names for them
//! - `parts`: names for an item of a list, a value of a dict and a field, and the way to each
//! - `lent`: what a caller only lends, as a place
//! - `moving`: what is asked before something moves
//! - `given`: a thing that leaves its pointer

mod at;
mod given;
mod lent;
pub mod moving;
mod parts;
mod root;
#[cfg(test)]
mod tests;

pub use at::At;
pub use given::Given;
pub use lent::{Lent, LentMut};
pub use parts::{Entry, Field, Item, Names, Trail};
pub use root::Root;
