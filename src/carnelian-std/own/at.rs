//! Where a thing is.

use std::cell::RefCell;
use std::rc::Rc;

use crate::own::guards::{changing, looking, Changing, Looking};
use crate::own::parts::Trail;

/// Where a thing of the type `T` is: behind a pointer of its own, or inside of something else.
pub trait At<T: ?Sized> {
    /// The thing, to look at it.
    fn borrow(&self) -> Looking<'_, T>;

    /// The thing, to change it where it is. What moves its parts asks `moving` for it instead.
    fn borrow_mut(&self) -> Changing<'_, T>;

    /// The way to it, for names of its parts. A thing whose parts are never named has none, nor has
    /// one of Python for a thread that is not attached.
    fn trail(&self) -> Option<Trail<'_>>;
}

/// A thing without parts of its own that a name can stand for.
impl<T: ?Sized> At<T> for RefCell<T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        looking(RefCell::borrow(self))
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        changing(RefCell::borrow_mut(self))
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        None
    }
}

impl<T: ?Sized, P: At<T> + ?Sized> At<T> for Rc<P> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        (**self).borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        (**self).borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        (**self).trail()
    }
}

impl<T: ?Sized, P: At<T> + ?Sized> At<T> for &P {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        (**self).borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        (**self).borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        (**self).trail()
    }
}
