//! The pointer in a handle that may lead to an object of any kind of a class.

use std::marker::PhantomData;
use std::rc::Rc;

use crate::own::guards::{Changing, Looking};
use crate::own::kin::{Handle, Within};
use crate::own::parts::Trail;

/// A pointer `P` to an object that can do what `K` says and has a `T` in it.
pub struct Open<P, K: ?Sized, T> {
    pointer: P,
    of: PhantomData<fn(&K) -> T>,
}

impl<P: Handle<K>, K: ?Sized, T> Open<P, K, T> {
    /// The pointer for a cell.
    pub fn new(cell: Rc<K>) -> Self {
        Self { pointer: P::wrap(cell), of: PhantomData }
    }

    /// The cell, to ask it.
    pub fn cell(&self) -> Rc<K> {
        self.pointer.counted()
    }

    /// The same, without this pointer.
    pub fn into_cell(self) -> Rc<K> {
        self.pointer.into_counted()
    }

    /// Where the object is.
    pub fn place(&self) -> *const () {
        self.pointer.place()
    }
}

impl<P: Handle<K>, K: ?Sized + Within<T>, T> Open<P, K, T> {
    /// What the object has as one of this class, to look at it.
    #[inline]
    pub fn borrow(&self) -> Looking<'_, T> {
        self.pointer.looking()
    }

    /// The same, to change it.
    #[inline]
    pub fn borrow_mut(&self) -> Changing<'_, T> {
        self.pointer.changing()
    }

    /// The way to it, for names of its parts.
    pub fn trail(&self) -> Option<Trail<'_>> {
        self.pointer.way::<T>()
    }
}

impl<P: Clone, K: ?Sized, T> Clone for Open<P, K, T> {
    fn clone(&self) -> Self {
        Self { pointer: self.pointer.clone(), of: PhantomData }
    }
}
