//! The pointer and its public operations, each of which checks.

use std::cell::{Ref, RefCell, RefMut};
use std::mem::{forget, ManuallyDrop};
use std::rc::Rc;

use super::attachment::{is_attached, require};
use super::guards::{Reading, Writing};

/// One object that several names, and Python, can hold.
pub struct Shared<T>(ManuallyDrop<Rc<RefCell<T>>>);

/// A list that several names, and Python, can hold.
pub type List<T> = Shared<Vec<T>>;

// SAFETY: the counts and the borrow flag change only on a thread that is attached to the owner, so
// its GIL orders the changes. `Send` lets another thread change or drop the value; `Sync` lets two
// threads read it, as both may have a `&T` while one of them is detached.
unsafe impl<T: Send + Sync> Send for Shared<T> {}
unsafe impl<T: Send + Sync> Sync for Shared<T> {}

/// A new object. Nobody else has it, so there is nothing to check.
#[inline(always)]
pub fn new<T>(value: T) -> Shared<T> {
    Shared::from_rc(Rc::new(RefCell::new(value)))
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

    /// Wraps a counted pointer.
    #[inline(always)]
    pub(super) fn from_rc(rc: Rc<RefCell<T>>) -> Self {
        Self(ManuallyDrop::new(rc))
    }

    /// The counted pointer. Whoever changes a count through it must be attached.
    #[inline(always)]
    pub(super) fn rc(&self) -> &Rc<RefCell<T>> {
        &self.0
    }

    /// Borrows the value to read it, for somebody who is attached.
    #[inline(always)]
    pub(super) fn read(&self) -> Ref<'_, T> {
        self.0.try_borrow().unwrap_or_else(|_| still("being changed"))
    }

    /// Borrows the value to change it, for somebody who is attached.
    #[inline(always)]
    pub(super) fn write(&self) -> RefMut<'_, T> {
        self.0.try_borrow_mut().unwrap_or_else(|_| still("borrowed"))
    }

    /// Takes the counted pointer out, without a check.
    #[inline(always)]
    pub(super) fn into_rc(mut self) -> Rc<RefCell<T>> {
        // SAFETY: `self` is forgotten right after, so nobody takes it a second time.
        let rc = unsafe { ManuallyDrop::take(&mut self.0) };
        forget(self);
        rc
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

impl<T> Clone for Shared<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        require();
        Self(self.0.clone())
    }
}

impl<T> Drop for Shared<T> {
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
    /// Somebody still reads or changes it, or let go of the GIL while doing so.
    Borrowed,
}

/// Stops because of a borrow that has not ended.
#[cold]
#[inline(never)]
fn still(what: &str) -> ! {
    panic!("this object is still {what}, here or by code that let go of the GIL meanwhile")
}
