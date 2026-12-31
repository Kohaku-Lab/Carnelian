//! The pointers that Python has, too, as places.

use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use crate::own::at::At;
use crate::own::given::{still as has_another, Given};
use crate::own::guards::{Changing, Looking};
use crate::own::parts::Trail;
use crate::own::root::Root;
use crate::shared::python::{self, is_attached, require, still, HandleExt, Pointer};

/// One object with parts that stand right inside of it and can have names.
pub type Shared<T> = Pointer<Root<T>>;

/// A new object. Nobody else has it, so there is nothing to check.
#[inline]
pub fn shared<T>(value: T) -> Shared<T> {
    Pointer::from_rc(Root::new(value))
}

/// What an object holds, if this is its only name.
pub fn alone<T>(one: Shared<T>) -> Option<T> {
    require();
    Rc::into_inner(one.into_rc()).map(Root::into_inner)
}

/// Where an object is. Nothing is looked at there, so there is nothing to check.
pub fn place<T>(one: &Shared<T>) -> *const () {
    Rc::as_ptr(one.rc()).cast()
}

/// A thing without parts of its own that a name can stand for.
impl<T> At<T> for python::Shared<T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        require();
        Looking::shared(self.read())
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        require();
        Changing::shared(self.write())
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        None
    }
}

impl<T> At<T> for Shared<T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        require();
        let value = self.rc().cell().try_borrow();
        Looking::shared(value.unwrap_or_else(|_| still("being changed")))
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        require();
        let value = self.rc().cell().try_borrow_mut();
        Changing::shared(value.unwrap_or_else(|_| still("borrowed")))
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        // Where the names are does not change. Whoever looks at them is asked then.
        self.rc().trail().map(Trail::shared)
    }
}

impl<T> Given<T> for python::Shared<T> {
    fn given(self, line: &str) -> T {
        self.try_into_inside().unwrap_or_else(|_| has_another(line))
    }
}

impl<T> Given<T> for Shared<T> {
    fn given(self, line: &str) -> T {
        require();
        Rc::<Root<T>>::given(self.into_rc(), line)
    }
}

impl<T: crate::ToJson> crate::ToJson for Shared<T> {
    /// Writes this object while its interpreter protects the pointer.
    fn to_json(&self, out: &mut crate::JsonWriter) {
        require();
        self.rc().to_json(out);
    }
}

impl<T: crate::FromJson> crate::FromJson for Shared<T> {
    /// An object newly read from JSON gets a new pointer.
    fn from_json(
        input: &mut crate::JsonReader<'_>,
        start: usize,
        token: crate::JsonToken<'_>,
    ) -> std::result::Result<Self, crate::FieldError> {
        T::from_json(input, start, token).map(shared)
    }
}

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        shared(T::default())
    }
}

/// Two things that look the same are equal, whichever names stand for their parts.
impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        *At::borrow(self) == *At::borrow(other)
    }
}

impl<T: Eq> Eq for Shared<T> {}

impl<T: Debug> Debug for Shared<T> {
    /// Shows the thing. It never stops.
    fn fmt(&self, out: &mut Formatter<'_>) -> Result {
        let mut out = out.debug_struct("Root");
        let value = is_attached().then(|| self.rc().cell().try_borrow());
        match value {
            Some(Ok(value)) => out.field("inside", &*value).finish_non_exhaustive(),
            _ => out.field("inside", &format_args!("<borrowed>")).finish_non_exhaustive(),
        }
    }
}

impl<T: crate::Apart> crate::Pointer for Shared<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        shared(inside)
    }

    fn names(&self) -> usize {
        require();
        Rc::strong_count(self.rc())
    }

    fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
        with(&At::borrow(self))
    }

    fn change(&self, with: impl FnOnce(&mut T)) {
        with(&mut At::borrow_mut(self));
    }
}

impl<T: crate::Apart> crate::Apart for Shared<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_in(&self, copies: &mut crate::Copies) -> Self {
        copies.pointer(self)
    }
}
