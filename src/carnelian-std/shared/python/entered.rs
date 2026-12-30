//! The steps inside of a function that has checked where it begins, so these do not.

use std::cell::{Ref, RefMut};
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use super::attachment::{require, Attached};
use super::pointer::{shared, Shared};

/// A pointer of a program: [`Shared`], or a class around one.
pub trait Handle: Sized {
    /// What the object holds.
    type Inside;

    /// The pointer in it.
    fn pointer(&self) -> &Shared<Self::Inside>;

    /// The same with a pointer of its own.
    fn from_pointer(pointer: Shared<Self::Inside>) -> Self;

    /// The pointer alone.
    fn into_pointer(self) -> Shared<Self::Inside>;
}

/// What every pointer of a program can do. No class can do it in another way.
pub trait HandleExt: Handle {
    /// How many names hold the object.
    fn count(&self) -> usize {
        let pointer = self.pointer();
        require();
        Rc::strong_count(pointer.rc())
    }

    /// Where the object is. It is that of no other one while a name for it is there.
    fn place(&self) -> *const () {
        Rc::as_ptr(self.pointer().rc()).cast()
    }

    /// What the object holds, if this is its only name. Otherwise the name comes back.
    fn try_into_inside(self) -> Result<Self::Inside, Self> {
        let pointer = self.into_pointer();
        require();
        let inside = Rc::try_unwrap(pointer.into_rc());
        inside.map(|one| one.into_inner()).map_err(|rc| Self::from_pointer(Shared::from_rc(rc)))
    }

    /// What the object holds, or a copy of that if it has another name.
    fn into_inside(self) -> Self::Inside
    where
        Self::Inside: Clone,
    {
        self.try_into_inside().unwrap_or_else(|one| one.pointer().borrow().clone())
    }

    /// One more name for the object.
    #[doc(hidden)]
    #[inline(always)]
    fn clone_in<'a>(&self, at: &'a Attached<'_>) -> Held<'a, Self> {
        let pointer = self.pointer();
        at.confirm();
        Self::from_pointer(Shared::from_rc(pointer.rc().clone())).hold_in(at)
    }

    /// Makes this a name inside of a function.
    #[doc(hidden)]
    #[inline(always)]
    fn hold_in<'a>(self, at: &'a Attached<'_>) -> Held<'a, Self> {
        Held { handle: ManuallyDrop::new(self), at }
    }

    /// Borrows what the object holds to read it.
    #[doc(hidden)]
    #[inline(always)]
    fn borrow_in<'a>(&'a self, at: &'a Attached<'_>) -> ReadingIn<'a, Self::Inside> {
        let pointer = self.pointer();
        at.confirm();
        ReadingIn { value: ManuallyDrop::new(pointer.read()), at }
    }

    /// Borrows what the object holds to change it.
    #[doc(hidden)]
    #[inline(always)]
    fn borrow_mut_in<'a>(&'a self, at: &'a Attached<'_>) -> WritingIn<'a, Self::Inside> {
        let pointer = self.pointer();
        at.confirm();
        WritingIn { value: ManuallyDrop::new(pointer.write()), at }
    }
}

impl<H: Handle> HandleExt for H {}

impl<T> Handle for Shared<T> {
    type Inside = T;

    #[inline(always)]
    fn pointer(&self) -> &Shared<T> {
        self
    }

    #[inline(always)]
    fn from_pointer(pointer: Shared<T>) -> Self {
        pointer
    }

    #[inline(always)]
    fn into_pointer(self) -> Shared<T> {
        self
    }
}

/// A new object with a name inside of a function.
#[doc(hidden)]
#[inline(always)]
pub fn new_in<'a, T>(at: &'a Attached<'_>, value: T) -> Held<'a, Shared<T>> {
    shared(value).hold_in(at)
}

/// A name inside of a function. It lets go without a check.
#[doc(hidden)]
pub struct Held<'a, H: Handle> {
    handle: ManuallyDrop<H>,
    at: &'a Attached<'a>,
}

impl<H: Handle> Held<'_, H> {
    /// The name that may leave the function.
    #[inline(always)]
    pub fn into_handle(self) -> H {
        let mut this = ManuallyDrop::new(self);
        // SAFETY: `this` is never dropped, so nobody takes the handle a second time.
        unsafe { ManuallyDrop::take(&mut this.handle) }
    }
}

impl<H: Handle> Deref for Held<'_, H> {
    type Target = H;

    #[inline(always)]
    fn deref(&self) -> &H {
        &self.handle
    }
}

impl<H: Handle> Drop for Held<'_, H> {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: a value is dropped once.
        let pointer = unsafe { ManuallyDrop::take(&mut self.handle) }.into_pointer();
        self.at.confirm();
        drop(pointer.into_rc());
    }
}

/// The value, borrowed to read it inside of a function.
#[doc(hidden)]
pub struct ReadingIn<'a, T> {
    value: ManuallyDrop<Ref<'a, T>>,
    at: &'a Attached<'a>,
}

/// The value, borrowed to change it inside of a function.
#[doc(hidden)]
pub struct WritingIn<'a, T> {
    value: ManuallyDrop<RefMut<'a, T>>,
    at: &'a Attached<'a>,
}

impl<T> Deref for ReadingIn<'_, T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> Deref for WritingIn<'_, T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for WritingIn<'_, T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T> Drop for ReadingIn<'_, T> {
    #[inline(always)]
    fn drop(&mut self) {
        self.at.confirm();
        // SAFETY: a value is dropped once.
        unsafe { ManuallyDrop::drop(&mut self.value) }
    }
}

impl<T> Drop for WritingIn<'_, T> {
    #[inline(always)]
    fn drop(&mut self) {
        self.at.confirm();
        // SAFETY: a value is dropped once.
        unsafe { ManuallyDrop::drop(&mut self.value) }
    }
}
