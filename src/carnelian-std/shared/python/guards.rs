//! What a pointer lends, with the check at its end.

use std::cell::{Ref, RefMut};
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};

use super::attachment::is_attached;

/// The value, borrowed to read it.
///
/// One that ends on a detached thread leaves the object borrowed for ever: nobody can change it any
/// more, so whatever was read through it was right.
pub struct Reading<'b, T>(ManuallyDrop<Ref<'b, T>>);

/// The value, borrowed to change it. One that ends on a detached thread leaves it like that, too.
pub struct Writing<'b, T>(ManuallyDrop<RefMut<'b, T>>);

impl<'b, T> Reading<'b, T> {
    /// Lends a value that is borrowed already.
    #[inline(always)]
    pub(super) fn new(value: Ref<'b, T>) -> Self {
        Self(ManuallyDrop::new(value))
    }
}

impl<T> Deref for Reading<'_, T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<'b, T> Writing<'b, T> {
    /// Lends a value that is borrowed already.
    #[inline(always)]
    pub(super) fn new(value: RefMut<'b, T>) -> Self {
        Self(ManuallyDrop::new(value))
    }
}

impl<T> Deref for Writing<'_, T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Writing<'_, T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> Drop for Reading<'_, T> {
    #[inline(always)]
    fn drop(&mut self) {
        if is_attached() {
            // SAFETY: a value is dropped once.
            unsafe { ManuallyDrop::drop(&mut self.0) }
        }
    }
}

impl<T> Drop for Writing<'_, T> {
    #[inline(always)]
    fn drop(&mut self) {
        if is_attached() {
            // SAFETY: a value is dropped once.
            unsafe { ManuallyDrop::drop(&mut self.0) }
        }
    }
}
