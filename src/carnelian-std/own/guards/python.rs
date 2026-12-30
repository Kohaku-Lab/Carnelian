//! Those that know whether Python has the thing.

use std::cell::{Ref, RefMut};
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};

use crate::shared::python::{is_attached, require};

/// Lends what a cell of this thread has.
#[inline]
pub(in crate::own) fn looking<T: ?Sized>(value: Ref<'_, T>) -> Looking<'_, T> {
    Looking { value: ManuallyDrop::new(value), is_shared: false }
}

/// Lends what a cell of this thread has, to change it.
#[inline]
pub(in crate::own) fn changing<T: ?Sized>(value: RefMut<'_, T>) -> Changing<'_, T> {
    Changing { value: ManuallyDrop::new(value), is_shared: false }
}

/// A thing, borrowed to look at it. One of Python that ends on a detached thread stays borrowed for ever.
pub struct Looking<'b, T: ?Sized> {
    value: ManuallyDrop<Ref<'b, T>>,
    /// Whether Python has the thing, too.
    is_shared: bool,
}

impl<'b, T: ?Sized> Looking<'b, T> {
    /// Lends what Python has, too. The thread is attached.
    #[inline]
    pub(in crate::own) fn shared(value: Ref<'b, T>) -> Self {
        Self { value: ManuallyDrop::new(value), is_shared: true }
    }

    /// Lends only a part of the thing.
    #[inline]
    pub fn map<U: ?Sized>(this: Self, part: impl FnOnce(&T) -> &U) -> Looking<'b, U> {
        // When `part` stops, the borrow ends in there.
        if this.is_shared {
            require();
        }

        let mut this = ManuallyDrop::new(this);
        // SAFETY: `this` is never dropped, so nobody takes the value a second time.
        let value = Ref::map(unsafe { ManuallyDrop::take(&mut this.value) }, part);
        Looking { value: ManuallyDrop::new(value), is_shared: this.is_shared }
    }
}

impl<T: ?Sized> Deref for Looking<'_, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: ?Sized> Drop for Looking<'_, T> {
    #[inline]
    fn drop(&mut self) {
        if !self.is_shared || is_attached() {
            // SAFETY: a value is dropped once.
            unsafe { ManuallyDrop::drop(&mut self.value) }
        }
    }
}

/// A thing, borrowed to change it. One of Python that ends on a detached thread stays borrowed, too.
pub struct Changing<'b, T: ?Sized> {
    value: ManuallyDrop<RefMut<'b, T>>,
    /// Whether Python has the thing, too.
    is_shared: bool,
}

impl<'b, T: ?Sized> Changing<'b, T> {
    /// Lends what Python has, too. The thread is attached.
    #[inline]
    pub(in crate::own) fn shared(value: RefMut<'b, T>) -> Self {
        Self { value: ManuallyDrop::new(value), is_shared: true }
    }

    /// Lends only a part of the thing.
    #[inline]
    pub fn map<U: ?Sized>(this: Self, part: impl FnOnce(&mut T) -> &mut U) -> Changing<'b, U> {
        // When `part` stops, the borrow ends in there.
        if this.is_shared {
            require();
        }

        let mut this = ManuallyDrop::new(this);
        // SAFETY: `this` is never dropped, so nobody takes the value a second time.
        let value = RefMut::map(unsafe { ManuallyDrop::take(&mut this.value) }, part);
        Changing { value: ManuallyDrop::new(value), is_shared: this.is_shared }
    }
}

impl<T: ?Sized> Deref for Changing<'_, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: ?Sized> DerefMut for Changing<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: ?Sized> Drop for Changing<'_, T> {
    #[inline]
    fn drop(&mut self) {
        if !self.is_shared || is_attached() {
            // SAFETY: a value is dropped once.
            unsafe { ManuallyDrop::drop(&mut self.value) }
        }
    }
}
