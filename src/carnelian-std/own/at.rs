//! Where a thing is.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use crate::own::parts::Trail;

/// Where a thing of the type `T` is: behind a pointer of its own, or inside of something else.
pub trait At<T: ?Sized> {
    /// The thing, to look at it.
    fn borrow(&self) -> Ref<'_, T>;

    /// The thing, to change it where it is. What moves its parts asks `moving` for it instead.
    fn borrow_mut(&self) -> RefMut<'_, T>;

    /// The way to it, for names of its parts. A thing whose parts are never named has none.
    fn trail(&self) -> Option<Trail<'_>>;
}

/// A thing without parts of its own that a name can stand for.
impl<T: ?Sized> At<T> for RefCell<T> {
    #[inline]
    fn borrow(&self) -> Ref<'_, T> {
        RefCell::borrow(self)
    }

    #[inline]
    fn borrow_mut(&self) -> RefMut<'_, T> {
        RefCell::borrow_mut(self)
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        None
    }
}

impl<T: ?Sized, P: At<T> + ?Sized> At<T> for Rc<P> {
    #[inline]
    fn borrow(&self) -> Ref<'_, T> {
        (**self).borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> RefMut<'_, T> {
        (**self).borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        (**self).trail()
    }
}

impl<T: ?Sized, P: At<T> + ?Sized> At<T> for &P {
    #[inline]
    fn borrow(&self) -> Ref<'_, T> {
        (**self).borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> RefMut<'_, T> {
        (**self).borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        (**self).trail()
    }
}
