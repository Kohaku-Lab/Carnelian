//! Where a thing is.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::own::guards::{changing, looking, Changing, Looking};
use crate::own::parts::Trail;

/// An element borrowed for one use, whether it holds its data directly or through a handle.
pub trait Cell<T> {
    /// Places new data in the collection's chosen storage.
    fn from_data(value: T) -> Self;
    /// Reads the data in a single step.
    fn read_cell(&self) -> impl std::ops::Deref<Target = T>;
    /// Changes the data in a single step.
    fn write_cell(&mut self) -> impl std::ops::DerefMut<Target = T>;
    /// A read-only loan of this element.
    fn see(&self) -> impl At<T>;
    /// A loan that lets its holder update this element.
    fn edit(&mut self) -> impl At<T>;
}

impl<T> Cell<T> for T {
    fn from_data(value: T) -> Self {
        value
    }

    #[inline]
    fn read_cell(&self) -> impl std::ops::Deref<Target = T> {
        self
    }
    #[inline]
    fn write_cell(&mut self) -> impl std::ops::DerefMut<Target = T> {
        self
    }
    #[inline]
    fn see(&self) -> impl At<T> {
        crate::own::Lent::new(self)
    }
    #[inline]
    fn edit(&mut self) -> impl At<T> {
        crate::own::LentMut::new(self)
    }
}

impl<T> Cell<T> for Rc<RefCell<T>> {
    fn from_data(value: T) -> Self {
        Rc::new(RefCell::new(value))
    }

    #[inline]
    fn read_cell(&self) -> impl std::ops::Deref<Target = T> {
        self.as_ref().borrow()
    }
    #[inline]
    fn write_cell(&mut self) -> impl std::ops::DerefMut<Target = T> {
        RefCell::borrow_mut(self)
    }
    #[inline]
    fn see(&self) -> impl At<T> {
        self
    }
    #[inline]
    fn edit(&mut self) -> impl At<T> {
        &*self
    }
}

/// Where a thing of the type `T` is: behind a pointer of its own, or inside of something else.
pub trait At<T: ?Sized> {
    /// The thing, to look at it.
    fn borrow(&self) -> Looking<'_, T>;

    /// The thing, to change it where it is. What moves its parts asks `moving` for it instead.
    fn borrow_mut(&self) -> Changing<'_, T>;

    /// The way to it, for names of its parts. A thing whose parts are never named has none.
    fn trail(&self) -> Option<Trail<'_>>;

    /// The handle that may lead to a thing of a class below, if this is one. Otherwise it is of the very class
    /// that the type names.
    fn whole(&self) -> Option<&dyn Any> {
        None
    }
}

/// An optional place has a name to compare only while there is something there.
pub fn occupied<T>(place: &dyn At<Option<T>>) -> Option<&dyn At<Option<T>>> {
    place.borrow().is_some().then_some(place)
}

/// Registered parts have an identity even when each takes zero bytes. A whole object without
/// registered parts is in its own allocation, shared by all its handles.
pub fn same_place<A, B>(left: &dyn At<A>, right: &dyn At<B>) -> bool {
    match (left.trail(), right.trail()) {
        (Some(a), Some(b)) => a.is_at(b),
        (None, None) => {
            let (a, b) = (left.borrow(), right.borrow());
            std::ptr::from_ref(&*a).cast::<()>() == std::ptr::from_ref(&*b).cast::<()>()
        }
        _ => false,
    }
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

    #[inline]
    fn whole(&self) -> Option<&dyn Any> {
        (**self).whole()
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

    #[inline]
    fn whole(&self) -> Option<&dyn Any> {
        (**self).whole()
    }
}
