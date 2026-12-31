//! A cell that has a thing of some class in it.

use std::cell::{BorrowError, BorrowMutError, Ref, RefCell, RefMut};

use crate::own::at::At;
use crate::own::parts::Trail;
use crate::own::root::Root;

/// A cell with a `T` in it. That is all of it, or the part that a class has from the one above.
pub trait Within<T>: 'static {
    /// The `T`, to look at it.
    fn look(&self) -> Result<Ref<'_, T>, BorrowError>;

    /// The `T`, to change it.
    fn change(&self) -> Result<RefMut<'_, T>, BorrowMutError>;

    /// The way to it, for names of its parts. A thing whose parts are never named has none.
    fn way(&self) -> Option<Trail<'_>>;
}

impl<T: 'static> Within<T> for RefCell<T> {
    #[inline]
    fn look(&self) -> Result<Ref<'_, T>, BorrowError> {
        self.try_borrow()
    }

    #[inline]
    fn change(&self) -> Result<RefMut<'_, T>, BorrowMutError> {
        self.try_borrow_mut()
    }

    #[inline]
    fn way(&self) -> Option<Trail<'_>> {
        None
    }
}

impl<T: 'static> Within<T> for Root<T> {
    #[inline]
    fn look(&self) -> Result<Ref<'_, T>, BorrowError> {
        self.cell().try_borrow()
    }

    #[inline]
    fn change(&self) -> Result<RefMut<'_, T>, BorrowMutError> {
        self.cell().try_borrow_mut()
    }

    #[inline]
    fn way(&self) -> Option<Trail<'_>> {
        At::trail(self)
    }
}
