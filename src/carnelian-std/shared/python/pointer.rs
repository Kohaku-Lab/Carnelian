//! The pointer and its public operations, each of which checks.

use std::cell::{Ref, RefCell, RefMut};
use std::mem::{forget, ManuallyDrop};
use std::rc::Rc;

use super::attachment::{is_attached, require};
use super::entered::HandleExt;
use super::guards::{Reading, Writing};
#[cfg(feature = "own")]
use crate::own::Root;

/// A pointer to a cell that several names, and Python, can hold.
pub struct Pointer<C: ?Sized>(ManuallyDrop<Rc<C>>);

/// One object that several names, and Python, can hold.
pub type Shared<T> = Pointer<RefCell<T>>;

/// A list that several names, and Python, can hold.
pub type List<T> = Shared<Vec<T>>;

/// What is in a cell. A trait object has as its own what every kind of it has.
///
/// # Safety
///
/// Where `Inner` is `Send` and `Sync`, so is all that is in the cell.
pub unsafe trait Content {
    /// What is in it.
    type Inner: ?Sized;
}

// SAFETY: it is what is in it.
unsafe impl<T> Content for RefCell<T> {
    /// The thing itself.
    type Inner = T;
}
// SAFETY: the same.
#[cfg(feature = "own")]
unsafe impl<T> Content for Root<T> {
    /// The thing itself.
    type Inner = T;
}

/// A cell with something that every thread may use. What every kind of a class can do asks for it.
///
/// # Safety
///
/// All that is in the cell is `Send` and `Sync`.
pub unsafe trait Crosses {}

// SAFETY: the bounds say so.
unsafe impl<T: Send + Sync> Crosses for RefCell<T> {}
// SAFETY: the same.
#[cfg(feature = "own")]
unsafe impl<T: Send + Sync> Crosses for Root<T> {}

// SAFETY: the counts, the borrow flag and the names for parts change only on a thread that is attached to
// the owner, so its GIL orders the changes. `Send` lets another thread change or drop the value; `Sync`
// lets two threads read it, as both may have a `&T` while one of them is detached.
unsafe impl<C: Content + ?Sized> Send for Pointer<C> where C::Inner: Send + Sync {}
unsafe impl<C: Content + ?Sized> Sync for Pointer<C> where C::Inner: Send + Sync {}

/// A new object. Nobody else has it, so there is nothing to check.
#[inline(always)]
pub fn shared<T>(value: T) -> Shared<T> {
    Shared::from_rc(Rc::new(RefCell::new(value)))
}

/// What an object holds, if this is its only name.
pub fn alone<T>(one: Shared<T>) -> Option<T> {
    one.try_into_inside().ok()
}

/// Where an object is. Nothing is looked at there, so there is nothing to check.
pub fn place<T>(one: &Shared<T>) -> *const () {
    HandleExt::place(one)
}

impl<C: ?Sized> Pointer<C> {
    /// Wraps a counted pointer.
    #[inline(always)]
    pub(crate) fn from_rc(rc: Rc<C>) -> Self {
        Self(ManuallyDrop::new(rc))
    }

    /// The counted pointer. Whoever changes a count through it must be attached.
    #[inline(always)]
    pub(crate) fn rc(&self) -> &Rc<C> {
        &self.0
    }

    /// Takes the counted pointer out, without a check.
    #[inline(always)]
    pub(crate) fn into_rc(mut self) -> Rc<C> {
        // SAFETY: `self` is forgotten right after, so nobody takes it a second time.
        let rc = unsafe { ManuallyDrop::take(&mut self.0) };
        forget(self);
        rc
    }
}

impl<T> Shared<T> {
    /// Borrows the value to read it.
    #[inline(always)]
    pub fn borrow(&self) -> Reading<'_, T> {
        require();
        Reading::new(self.read())
    }

    /// Borrows the value to change it.
    #[inline(always)]
    pub fn borrow_mut(&self) -> Writing<'_, T> {
        require();
        Writing::new(self.write())
    }

    /// Borrows the value to read it, for somebody who is attached.
    #[inline(always)]
    pub(crate) fn read(&self) -> Ref<'_, T> {
        self.0.try_borrow().unwrap_or_else(|_| still("being changed"))
    }

    /// Borrows the value to change it, for somebody who is attached.
    #[inline(always)]
    pub(crate) fn write(&self) -> RefMut<'_, T> {
        self.0.try_borrow_mut().unwrap_or_else(|_| still("borrowed"))
    }

    /// Borrows the value to read it, or says why not.
    pub fn try_borrow(&self) -> Result<Reading<'_, T>, Unusable> {
        self.check()?;
        let value = self.0.try_borrow().map_err(|_| Unusable::Borrowed)?;
        Ok(Reading::new(value))
    }

    /// Borrows the value to change it, or says why not.
    pub fn try_borrow_mut(&self) -> Result<Writing<'_, T>, Unusable> {
        self.check()?;
        let value = self.0.try_borrow_mut().map_err(|_| Unusable::Borrowed)?;
        Ok(Writing::new(value))
    }

    /// Why the object cannot be used at all, if so.
    fn check(&self) -> Result<(), Unusable> {
        is_attached().then_some(()).ok_or(Unusable::Detached)
    }
}

impl<C: ?Sized> Clone for Pointer<C> {
    #[inline(always)]
    fn clone(&self) -> Self {
        require();
        Self(self.0.clone())
    }
}

impl<C: ?Sized> Drop for Pointer<C> {
    /// Lets go of the object. A detached thread leaves it alone, and it is never freed.
    #[inline(always)]
    fn drop(&mut self) {
        if is_attached() {
            // SAFETY: a value is dropped once.
            unsafe { ManuallyDrop::drop(&mut self.0) }
        }
    }
}

/// Why an object cannot be used now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// This thread is not attached to the Python that the object belongs to.
    Detached,
    /// Somebody still reads or changes it, or let go of the GIL while doing so. Of a constant: it
    /// needs itself.
    Borrowed,
}

/// Stops because of a borrow that has not ended.
#[cold]
#[inline(never)]
pub(crate) fn still(what: &str) -> ! {
    panic!("this object is still {what}, here or by code that let go of the GIL meanwhile")
}
