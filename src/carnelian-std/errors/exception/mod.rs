//! A shared, thread-local error with its concrete payload and optional replacement cause.

use std::any::Any;
use std::cell::OnceCell;
use std::error::Error;
use std::fmt::{self, Debug, Display};
use std::marker::PhantomData;
use std::rc::Rc;

mod chain;
mod delivery;
#[cfg(test)]
mod tests;

/// A concrete error that can be borrowed or recovered by type.
trait Payload: Any + Error {}
impl<E: 'static + Error> Payload for E {}

/// The error to report. An explicit cause, including the absence of one, replaces the payload's.
#[derive(Clone)]
struct Record {
    error: Rc<dyn Payload>,
    text: OnceCell<String>,
    family: &'static str,
    cause: Cause,
    earlier: Vec<Earlier>,
}

/// A concrete prior error, local to this thread or carried from another one.
type Earlier = Result<Rc<dyn Error>, std::sync::Arc<dyn Error + Send + Sync>>;

/// What the caller should see when asking for the cause.
#[derive(Clone)]
enum Cause {
    Original,
    Given(chain::Link),
    Concrete(Rc<dyn delivery::Transport>),
}

/// The built-in family of an error, independent of the particular type it carries.
pub trait Family {
    /// The spelling used by an `except` clause.
    const NAME: &'static str;
}

/// A failure that can represent any member of the indicated family.
#[repr(transparent)]
pub struct Thrown<K>(Rc<Record>, PhantomData<K>);

/// An error constructed with a message, rather than converted from a more specific error.
#[derive(Debug)]
struct Message(String);

impl Display for Message {
    /// The supplied message, without quotes.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Error for Message {}

impl<K> Clone for Thrown<K> {
    /// Another handle to the same error, including errors whose type does not implement Clone.
    fn clone(&self) -> Self {
        Self(self.0.clone(), PhantomData)
    }
}

impl<K: Family> Thrown<K> {
    /// An error of this family with a message.
    pub fn new(message: String) -> Self {
        Self::wrap(Message(message))
    }

    /// A concrete member of this family.
    pub fn wrap<E: Error + 'static>(error: E) -> Self {
        let record = Record {
            error: Rc::new(error),
            text: OnceCell::new(),
            family: K::NAME,
            cause: Cause::Original,
            earlier: Vec::new(),
        };
        Self(Rc::new(record), PhantomData)
    }

    /// The supplied message or the text of a concrete payload.
    pub fn message(&self) -> &String {
        if let Some(message) = self.downcast_ref::<Message>() {
            return &message.0;
        }
        self.0.text.get_or_init(|| self.to_string())
    }

    /// The original error beneath the family, still carrying its data.
    pub fn error(&self) -> &(dyn Error + 'static) {
        self.0.error.as_ref()
    }

    /// The built-in family that the value was raised as before conversion to the root.
    pub fn family(&self) -> &'static str {
        self.0.family
    }

    /// Whether this holds a concrete error of the requested Rust type.
    pub fn is<E: Error + 'static>(&self) -> bool {
        self.error().is::<E>()
    }

    /// Select a typed handler without taking a possibly shared payload out of its carrier.
    pub fn select<E: Error + 'static>(self) -> Result<Self, Self> {
        if self.is::<E>() {
            Ok(self)
        } else {
            Err(self)
        }
    }

    /// The concrete payload, when its type agrees.
    pub fn downcast_ref<E: Error + 'static>(&self) -> Option<&E> {
        self.error().downcast_ref::<E>()
    }

    /// Exclusive access to the actual payload, never to a copy of it.
    #[track_caller]
    pub fn downcast_mut<E: Error + 'static>(&mut self) -> Option<&mut E> {
        if !self.is::<E>() {
            return None;
        }

        let shared = "this error is still held elsewhere and cannot be changed";
        let record = Rc::get_mut(&mut self.0).expect(shared);
        let error: &mut dyn Any = Rc::get_mut(&mut record.error).expect(shared);
        record.text.take();
        error.downcast_mut()
    }

    /// The owned payload of an unshared error, or the original handle if it cannot be taken.
    pub fn downcast<E: Error + 'static>(self) -> Result<E, Self> {
        if !self.is::<E>() || Rc::strong_count(&self.0.error) != 1 {
            return Err(self);
        }
        let record = Rc::try_unwrap(self.0).map_err(|record| Self(record, PhantomData))?;
        let error: Rc<dyn Any> = record.error;
        let concrete = error.downcast::<E>().expect("the error has this type");
        Ok(Rc::try_unwrap(concrete).expect("the error has a single owner"))
    }

    /// A concrete Carnelian error, copied only if another handle still needs it.
    pub fn recover<E: Error + Clone + 'static>(self) -> Result<E, Self> {
        if !self.is::<E>() {
            return Err(self);
        }
        let record = Rc::unwrap_or_clone(self.0);
        let error: Rc<dyn Any> = record.error;
        let concrete = error.downcast::<E>().expect("the error has this type");
        Ok(Rc::unwrap_or_clone(concrete))
    }

    /// A concrete failure with the cause supplied at the most recent explicit `from`.
    pub fn recover_with<E: Error + Clone + 'static>(
        self,
        set: fn(E, Option<Rc<dyn Error>>) -> E,
    ) -> Result<E, Self> {
        let cause = self.0.cause.clone();
        let value = self.recover()?;
        Ok(match cause {
            Cause::Original => value,
            Cause::Given(mut one) => set(value, one.0.take()),
            Cause::Concrete(one) => set(value, Some(one)),
        })
    }

    /// Earlier failures in the order they crossed cleanup.
    pub fn contexts(&self) -> impl Iterator<Item = &(dyn Error + 'static)> {
        self.0.earlier.iter().map(|one| match one {
            Ok(local) => local.as_ref(),
            Err(portable) => portable.as_ref() as _,
        })
    }

    /// This failure followed by its predecessors.
    #[doc(hidden)]
    pub fn __history(self) -> Vec<Earlier>
    where
        K: 'static,
    {
        let mut earlier = self.0.earlier.clone();
        earlier.insert(0, Ok(Rc::new(self)));
        earlier
    }

    /// The same failure with additional cleanup history.
    #[doc(hidden)]
    pub fn __during(mut self, mut prior: Vec<Earlier>, append: bool) -> Self {
        let earlier = &mut Rc::make_mut(&mut self.0).earlier;
        if append {
            earlier.append(&mut prior);
        } else {
            prior.append(earlier);
            *earlier = prior;
        }
        self
    }

    /// The same error with the specified cause.
    pub fn because(self, cause: Rc<dyn Error>) -> Self {
        self.__set_cause(Some(cause))
    }

    /// The same error with a replacement cause, including `from None`.
    #[doc(hidden)]
    pub fn __set_cause(mut self, cause: Option<Rc<dyn Error>>) -> Self {
        Rc::make_mut(&mut self.0).cause = Cause::Given(chain::Link(cause));
        self
    }
}

impl<K: Family> Display for Thrown<K> {
    /// The text of the concrete error.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(self.error(), out)
    }
}

impl<K: Family> Debug for Thrown<K> {
    /// The real error name and fields, or the built-in name and message.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(message) = self.downcast_ref::<Message>() {
            return out.debug_tuple(self.family()).field(&message.0).finish();
        }
        Debug::fmt(self.error(), out)
    }
}

impl<K: Family> Error for Thrown<K> {
    /// The original cause unless an explicit `from` supplied another one.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.0.cause {
            Cause::Original => self.error().source(),
            Cause::Given(one) => one.0.as_deref(),
            Cause::Concrete(one) => Some(one.as_ref()),
        }
    }
}

/// A built-in error and its conversion to and from the root error.
macro_rules! family {
    ($name:ident, $tag:ident) => {
        /// The tag of this family.
        #[doc(hidden)]
        pub enum $tag {}
        impl Family for $tag {
            const NAME: &'static str = stringify!($name);
        }
        /// An error of this built-in family.
        pub type $name = Thrown<$tag>;
    };
    (child $name:ident, $tag:ident) => {
        family!($name, $tag);
        impl From<$name> for Exception {
            /// The same error in the place of the root.
            fn from(one: $name) -> Self {
                Self(one.0, PhantomData)
            }
        }
        impl TryFrom<Exception> for $name {
            type Error = Exception;
            /// The same error if it belongs to this family.
            fn try_from(one: Exception) -> Result<Self, Self::Error> {
                if one.family() == $tag::NAME {
                    Ok(Self(one.0, PhantomData))
                } else {
                    Err(one)
                }
            }
        }
    };
}

family!(Exception, Root);
family!(child ValueError, Value);
family!(child TypeError, Type);
family!(child RuntimeError, Runtime);
family!(child IndexError, Index);

impl From<std::io::Error> for Exception {
    /// An input or output failure in a function that can raise any error.
    fn from(error: std::io::Error) -> Self {
        Self::wrap(error)
    }
}
