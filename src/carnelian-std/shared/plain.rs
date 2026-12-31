//! Pointers for one thread. They have what those for Python have, and check nothing.

use std::cell::{Ref, RefCell, RefMut};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::apart::Apart;

/// One object that several names hold.
pub type Shared<T> = Rc<RefCell<T>>;

/// A list that several names hold.
pub type List<T> = Shared<Vec<T>>;

/// What an object holds, if this is its only name.
pub fn alone<T>(one: Shared<T>) -> Option<T> {
    one.try_into_inside().ok()
}

/// Where an object is.
pub fn place<T>(one: &Shared<T>) -> *const () {
    HandleExt::place(one)
}

/// Stands where the pointers for Python have a proof.
#[doc(hidden)]
pub struct Attached<'a>(PhantomData<(&'a (), *mut ())>);

impl Attached<'_> {
    /// Runs `body`.
    ///
    /// # Safety
    /// There is nothing to keep here. It is for the text that both kinds share.
    #[inline(always)]
    pub unsafe fn enter<R>(body: impl for<'a> FnOnce(&Attached<'a>) -> R) -> R {
        body(&Attached(PhantomData))
    }
}

/// A new object.
#[inline(always)]
pub fn shared<T>(value: T) -> Shared<T> {
    Rc::new(RefCell::new(value))
}

/// A new object with a name inside of a function.
#[doc(hidden)]
#[inline(always)]
pub fn new_in<T>(_: &Attached<'_>, value: T) -> Shared<T> {
    shared(value)
}

impl<T: Apart> crate::apart::Pointer for Shared<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        shared(inside)
    }

    fn names(&self) -> usize {
        Rc::strong_count(self)
    }

    fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
        with(&self.borrow())
    }

    fn change(&self, with: impl FnOnce(&mut T)) {
        with(&mut self.borrow_mut());
    }
}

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
        Rc::strong_count(self.pointer())
    }

    /// Where the object is. It is that of no other one while a name for it is there.
    fn place(&self) -> *const () {
        Rc::as_ptr(self.pointer()).cast()
    }

    /// What the object holds, if this is its only name. Otherwise the name comes back.
    fn try_into_inside(self) -> Result<Self::Inside, Self> {
        let inside = Rc::try_unwrap(self.into_pointer());
        inside.map(RefCell::into_inner).map_err(Self::from_pointer)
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
    fn clone_in(&self, _: &Attached<'_>) -> Self {
        Self::from_pointer(self.pointer().clone())
    }

    /// Makes this a name inside of a function.
    #[doc(hidden)]
    #[inline(always)]
    fn hold_in(self, _: &Attached<'_>) -> Self {
        self
    }

    /// The name that may leave the function.
    #[doc(hidden)]
    #[inline(always)]
    fn into_handle(self) -> Self {
        self
    }

    /// Borrows what the object holds to read it.
    #[doc(hidden)]
    #[inline(always)]
    fn borrow_in<'a>(&'a self, _: &'a Attached<'_>) -> Ref<'a, Self::Inside> {
        self.pointer().borrow()
    }

    /// Borrows what the object holds to change it.
    #[doc(hidden)]
    #[inline(always)]
    fn borrow_mut_in<'a>(&'a self, _: &'a Attached<'_>) -> RefMut<'a, Self::Inside> {
        self.pointer().borrow_mut()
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
