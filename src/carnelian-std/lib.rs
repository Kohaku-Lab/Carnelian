//! The types that programs of Carnelian use where Rust has none that does the same.
//!
//! [`Dict`] and [`Set`] keep the order in which things came, as those of Python do, and take something out in
//! the same short time wherever it stands.

mod dict;
mod set;

pub use dict::{Dict, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
pub use hashbrown::Equivalent;
pub use set::{IntoMembers, Members, Set};
