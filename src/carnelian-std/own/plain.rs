//! Pointers of one thread to things with parts, by the names that those for Python have, too.

use std::rc::Rc;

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
