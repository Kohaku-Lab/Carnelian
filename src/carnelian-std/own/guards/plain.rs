//! Those of a `RefCell`, as they are.

pub use std::cell::{Ref as Looking, RefMut as Changing};

/// Lends what a cell has.
#[inline]
pub(in crate::own) fn looking<T: ?Sized>(value: Looking<'_, T>) -> Looking<'_, T> {
    value
}

/// Lends what a cell has, to change it.
#[inline]
pub(in crate::own) fn changing<T: ?Sized>(value: Changing<'_, T>) -> Changing<'_, T> {
    value
}
