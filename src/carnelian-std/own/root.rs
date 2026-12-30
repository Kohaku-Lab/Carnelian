//! Pointers to things with parts that stand right inside of them.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use crate::own::at::At;
use crate::own::parts::{Names, Trail};

/// What a pointer to a thing with owned parts points to: the thing, and the names for its parts.
#[derive(Debug, Default)]
pub struct Root<T> {
    names: Names,
    inside: RefCell<T>,
}

impl<T> Root<T> {
    /// A new pointer to a thing.
    #[allow(clippy::new_ret_no_self)]
    #[inline]
    pub fn new(inside: T) -> Rc<Self> {
        Rc::new(Self { names: Names::default(), inside: RefCell::new(inside) })
    }

    /// The thing, once nobody points to it any more.
    #[inline]
    pub fn into_inner(self) -> T {
        self.inside.into_inner()
    }
}

/// Two things that look the same are equal, whichever names stand for their parts.
impl<T: PartialEq> PartialEq for Root<T> {
    fn eq(&self, other: &Self) -> bool {
        self.inside == other.inside
    }
}

impl<T: Eq> Eq for Root<T> {}

impl<T> At<T> for Root<T> {
    #[inline]
    fn borrow(&self) -> Ref<'_, T> {
        self.inside.borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> RefMut<'_, T> {
        self.inside.borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        Some(Trail::start(&self.names))
    }
}
