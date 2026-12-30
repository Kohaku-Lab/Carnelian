//! Pointers to things with parts that stand right inside of them.

use std::cell::RefCell;
use std::rc::Rc;

use crate::own::at::At;
use crate::own::guards::{changing, looking, Changing, Looking};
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

    /// Where the thing is.
    #[cfg(feature = "python")]
    #[inline]
    pub(super) fn cell(&self) -> &RefCell<T> {
        &self.inside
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
    fn borrow(&self) -> Looking<'_, T> {
        looking(self.inside.borrow())
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        changing(self.inside.borrow_mut())
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        Some(Trail::start(&self.names))
    }
}
