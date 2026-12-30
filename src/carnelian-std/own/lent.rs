//! What a caller only lends, as a place.

use std::cell::{Ref, RefCell, RefMut};

use crate::own::at::At;
use crate::own::guards::{changing, looking, Changing, Looking};
use crate::own::parts::{Names, Trail};

/// A thing that is lent to be looked at.
#[derive(Debug)]
pub struct Lent<'a, T: ?Sized> {
    inside: RefCell<&'a T>,
}

/// A thing that is lent to be changed.
#[derive(Debug)]
pub struct LentMut<'a, T: ?Sized> {
    names: Names,
    inside: RefCell<&'a mut T>,
}

impl<'a, T: ?Sized> Lent<'a, T> {
    /// The place of a thing that is lent.
    #[inline]
    pub fn new(inside: &'a T) -> Self {
        Self { inside: RefCell::new(inside) }
    }
}

/// Two names for the same thing, which neither of them changes.
impl<T: ?Sized> Clone for Lent<'_, T> {
    #[inline]
    fn clone(&self) -> Self {
        Self::new(*self.inside.borrow())
    }
}

impl<'a, T: ?Sized> LentMut<'a, T> {
    /// The place of a thing that is lent. Whoever lends it asked `moving` before.
    #[inline]
    pub fn new(inside: &'a mut T) -> Self {
        Self { names: Names::default(), inside: RefCell::new(inside) }
    }
}

impl<T: ?Sized> At<T> for Lent<'_, T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        looking(Ref::map(self.inside.borrow(), |inside| *inside))
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        unreachable!("the compiler lets nobody change what is lent to be looked at")
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        Some(Trail::still())
    }
}

impl<T: ?Sized> At<T> for LentMut<'_, T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        looking(Ref::map(self.inside.borrow(), |inside| &**inside))
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        changing(RefMut::map(self.inside.borrow_mut(), |inside| &mut **inside))
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        Some(Trail::start(&self.names))
    }
}
