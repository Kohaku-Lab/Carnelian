//! What a pointer can do because the value behind it can. Each checks, as `borrow` does.

use std::cmp::Ordering;
use std::fmt::{Debug, Formatter, Result};

use super::entered::HandleExt;
#[cfg(feature = "serde")]
use super::pointer::Unusable;
use super::pointer::{shared, Shared};
use crate::apart::Copies;
use crate::{Apart, FieldError, FromJson, JsonReader, JsonToken, JsonWriter, ToJson};

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        shared(T::default())
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        *self.borrow() == *other.borrow()
    }
}

impl<T: Eq> Eq for Shared<T> {}

impl<T: PartialOrd> PartialOrd for Shared<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.borrow().partial_cmp(&*other.borrow())
    }
}

impl<T: Ord> Ord for Shared<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.borrow().cmp(&*other.borrow())
    }
}

impl<T: Debug> Debug for Shared<T> {
    /// Shows the same as a `RefCell`, and never stops.
    fn fmt(&self, out: &mut Formatter<'_>) -> Result {
        let mut out = out.debug_struct("RefCell");
        match self.try_borrow() {
            Ok(value) => out.field("value", &*value).finish(),
            Err(_) => out.field("value", &format_args!("<borrowed>")).finish(),
        }
    }
}

impl<T: Apart> Apart for Shared<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        copies.pointer(self)
    }

    fn empty() -> Option<Self> {
        T::empty().map(shared)
    }
}

impl<T: Apart> crate::apart::Pointer for Shared<T> {
    type Inside = T;

    fn begun(inside: T) -> Self {
        shared(inside)
    }

    fn names(&self) -> usize {
        self.count()
    }

    fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
        with(&self.borrow())
    }

    fn change(&self, with: impl FnOnce(&mut T)) {
        with(&mut self.borrow_mut());
    }
}

impl<T: FromJson> FromJson for Shared<T> {
    /// Reads a value into a new object.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> std::result::Result<Self, FieldError> {
        T::from_json(reader, start, token).map(shared)
    }
}

impl<T: ToJson> ToJson for Shared<T> {
    /// Writes the value without copying it.
    fn to_json(&self, out: &mut JsonWriter) {
        if self.count() == 1 {
            return self.borrow().to_json(out);
        }

        out.shared(self.place().addr(), &*self.borrow());
    }
}

#[cfg(feature = "serde")]
impl<T: serde::Serialize> serde::Serialize for Shared<T> {
    /// Writes the value. One that somebody changes is an error, as with a `RefCell`.
    fn serialize<S: serde::Serializer>(&self, out: S) -> std::result::Result<S::Ok, S::Error> {
        match self.try_borrow() {
            Ok(value) => value.serialize(out),
            Err(Unusable::Borrowed) => Err(serde::ser::Error::custom("already mutably borrowed")),
            Err(Unusable::Detached) => Err(serde::ser::Error::custom("not attached to Python")),
        }
    }
}

#[cfg(feature = "serde")]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Shared<T> {
    /// Reads a value into a new object.
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> std::result::Result<Self, D::Error> {
        T::deserialize(from).map(shared)
    }
}
