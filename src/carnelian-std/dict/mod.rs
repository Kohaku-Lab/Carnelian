//! A dict: values by their keys, in the order in which the keys came.

mod changing;
mod looking;
mod slots;
mod traits;
mod walking;

#[cfg(feature = "indexmap")]
mod indexmap;

pub use slots::Dict;
pub use walking::{
    Changed, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut, Walk,
};

#[cfg(test)]
mod tests;
