//! Things that stand right inside of others: in a list, in a dict or in a field, without a pointer.
//!
//! - `at`: where a thing is, whether that is behind a pointer or inside of something else
//! - `guards`: what a place lends
//! - `kin`: pointers to an object of a class or of one below it
//! - `root`: a pointer to something with such parts, which knows the names for them
//! - `parts`: names for an item of a list, a value of a dict and a field, and the way to each
//! - `lent`: what a caller only lends, as a place
//! - `moving`: what is asked before something moves
//! - `given`: a thing that leaves its pointer
//! - `handed`: what Python has of the parts, and how it puts things there
//! - `pointers`: a pointer to something with parts, for one thread and for those of Python

mod at;
mod given;
mod guards;
#[cfg(feature = "python")]
pub mod handed;
pub mod kin;
mod lent;
pub mod moving;
mod parts;
mod pointers;
mod root;
#[cfg(test)]
mod tests;

pub use at::{occupied, same_place, At, Cell};
pub use given::Given;
pub use guards::{Changing, Looking};
pub use lent::{Lent, LentMut};
pub use parts::{Entry, Field, Item, Names, Present, Trail};
pub use pointers::plain;
#[cfg(feature = "python")]
pub use pointers::python;
pub use root::Root;
