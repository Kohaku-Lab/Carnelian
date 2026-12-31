//! Pointers of Python to things that stand alone.

use std::rc::Rc;

use crate::own::at::At;
use crate::own::pointers::python::{alone, shared as whole, Shared as WithParts};
use crate::shared::python::{require, shared, HandleExt, Shared};

/// A pointer that Python has to a thing of its own, with parts that have names or without.
pub trait Whole: At<Self::Inside> + Clone + Send + Sync + 'static {
    /// The type of the thing.
    type Inside: 'static;

    /// A pointer to a new thing.
    fn begun(inside: Self::Inside) -> Self;

    /// How many pointers there are to the thing.
    fn holders(&self) -> usize;

    /// Where the thing is.
    fn spot(&self) -> usize;

    /// Whether nobody looks at it or changes it now.
    fn is_free(&self) -> bool;

    /// The thing itself, if this is the only pointer to it.
    fn alone(self) -> Option<Self::Inside>;
}

impl<T: Send + Sync + 'static> Whole for Shared<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        shared(inside)
    }

    fn holders(&self) -> usize {
        self.count()
    }

    fn spot(&self) -> usize {
        self.place().addr()
    }

    fn is_free(&self) -> bool {
        require();
        self.try_borrow_mut().is_ok()
    }

    fn alone(self) -> Option<T> {
        self.try_into_inside().ok()
    }
}

impl<T: Send + Sync + 'static> Whole for WithParts<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        whole(inside)
    }

    fn holders(&self) -> usize {
        require();
        Rc::strong_count(self.rc())
    }

    fn spot(&self) -> usize {
        Rc::as_ptr(self.rc()).addr()
    }

    fn is_free(&self) -> bool {
        require();
        self.rc().cell().try_borrow_mut().is_ok()
    }

    fn alone(self) -> Option<T> {
        alone(self)
    }
}
