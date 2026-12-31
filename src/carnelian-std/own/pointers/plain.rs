//! Pointers of one thread to things with parts, by the names that those for Python have, too.

use std::rc::Rc;

use crate::own::at::At;
use crate::own::root::Root;

/// One object that several names hold.
pub type Shared<T> = Rc<Root<T>>;

/// A new object.
#[inline]
pub fn shared<T>(value: T) -> Shared<T> {
    Root::new(value)
}

/// What an object holds, if this is its only name.
pub fn alone<T>(one: Shared<T>) -> Option<T> {
    Rc::into_inner(one).map(Root::into_inner)
}

/// Where an object is.
pub fn place<T>(one: &Shared<T>) -> *const () {
    Rc::as_ptr(one).cast()
}

impl<T: crate::Apart> crate::Pointer for Shared<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        shared(inside)
    }

    fn names(&self) -> usize {
        Rc::strong_count(self)
    }

    fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
        with(&At::borrow(&**self))
    }

    fn change(&self, with: impl FnOnce(&mut T)) {
        with(&mut At::borrow_mut(&**self));
    }
}

impl<T: crate::Apart> crate::ApartRc for Root<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_rc(this: &Rc<Self>, copies: &mut crate::Copies) -> Rc<Self> {
        copies.pointer(this)
    }
}
