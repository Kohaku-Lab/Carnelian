//! What a place lends: `Looking` to look at a thing, and `Changing` to change it.
//!
//! - `plain`: they are those of a `RefCell`
//! - `python`: they can also come from a pointer that Python has, and ask at their end whether the
//!   thread is still attached. The feature `python` puts them in place of the others

#[cfg(not(feature = "python"))]
mod plain;
#[cfg(feature = "python")]
mod python;

#[cfg(not(feature = "python"))]
pub(super) use plain::{changing, looking};
#[cfg(not(feature = "python"))]
pub use plain::{Changing, Looking};
#[cfg(feature = "python")]
pub(super) use python::{changing, looking};
#[cfg(feature = "python")]
pub use python::{Changing, Looking};
