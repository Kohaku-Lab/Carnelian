//! Ordered collections and optional services for Carnelian programs.
//!
//! [`Dict`] and [`Set`] keep the order in which things came, as those of Python do, and take something out in
//! the same short time wherever it stands.

mod dict;
mod set;

#[cfg(feature = "hash")]
pub mod hash;
#[cfg(feature = "log")]
pub mod log;
#[cfg(feature = "random")]
pub mod random;

pub use dict::{Dict, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
pub use hashbrown::Equivalent;
pub use set::{IntoMembers, Members, Set};
