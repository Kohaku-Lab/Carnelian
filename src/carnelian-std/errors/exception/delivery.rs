//! A failure in transit contains the data needed to make its local handles at the destination.

use std::any::Any;
use std::error::Error;
use std::rc::Rc;

use super::chain::{Handle, Link};
use super::{Cause, Family, Message, Payload, Record, Thrown};
use crate::Parsed;

/// A constructor whose captured data, but not necessarily its result, can cross threads.
type Delivery<T> = Box<dyn FnOnce() -> T + Send>;

/// The payload of a known error, after the worker has released all its locals.
fn take<T: 'static>(error: Rc<dyn Any>) -> T {
    let typed = error.downcast::<T>().expect("wrong worker error type");
    Rc::into_inner(typed).expect("a worker error is still held elsewhere")
}

/// The data of a concrete error and the handle it receives on arrival.
fn direct<T: Error + Send + 'static>(error: Rc<dyn Any>) -> Delivery<Rc<dyn Payload>> {
    let data = take::<T>(error);
    Box::new(move || Rc::new(data))
}

/// The built-in errors that may be wrapped by a family.
fn builtin(error: Rc<dyn Any>) -> Delivery<Rc<dyn Payload>> {
    if error.is::<Message>() {
        direct::<Message>(error)
    } else if error.is::<Parsed>() {
        direct::<Parsed>(error)
    } else {
        direct::<std::io::Error>(error)
    }
}

/// A concrete cause whose type is still available for the transfer.
pub(super) trait Transport: Payload {
    /// The data needed to reconstruct this cause.
    fn send(self: Rc<Self>) -> Delivery<Cause>;
}

impl<T: Error + Send + 'static> Transport for T {
    /// Move the original cause without erasing its type.
    fn send(self: Rc<Self>) -> Delivery<Cause> {
        let value = Rc::into_inner(self).expect("a worker cause is still held elsewhere");
        Box::new(move || Cause::Concrete(Rc::new(value)))
    }
}

/// A cause stays distinct from both the payload and the cleanup history.
fn because(cause: Cause) -> Delivery<Cause> {
    match cause {
        Cause::Original => Box::new(|| Cause::Original),
        Cause::Given(one) if one.0.is_none() => Box::new(|| Cause::Given(Link(None))),
        Cause::Concrete(error) => error.send(),
        Cause::Given(_) => unreachable!("unresolved worker error cause"),
    }
}

impl<K: Family + 'static> Thrown<K> {
    /// A typed cause on a failure that can reach a worker boundary.
    #[doc(hidden)]
    pub fn __because<E: Error + Send + 'static>(mut self, error: Rc<E>) -> Self {
        Rc::make_mut(&mut self.0).cause = Cause::Concrete(error);
        self
    }

    /// The closed set of built-in failures.
    #[doc(hidden)]
    pub fn __post(self) -> Delivery<Self> {
        self.__post_with(|_| unreachable!("unresolved worker error payload"))
    }

    /// A family with an additional set of concrete errors defined in the program.
    #[doc(hidden)]
    pub fn __post_with(self, other: impl Fn(Rc<dyn Any>) -> Delivery<Self>) -> Delivery<Self> {
        let mut links: Vec<(Delivery<Self>, Handle)> = Vec::new();
        let mut current = self.0;
        let (last, cause) = loop {
            let mut record = Rc::unwrap_or_clone(current);
            let mut cause = std::mem::replace(&mut record.cause, Cause::Original);
            let make = Self::payload(record, &other);

            let Cause::Given(link) = &mut cause else { break (make, cause) };
            let Some((next, wrap)) = link.next() else { break (make, cause) };
            links.push((make, wrap));
            current = next;
        };

        if links.is_empty() && matches!(cause, Cause::Original) {
            return last;
        }

        let end = because(cause);
        Box::new(move || {
            let mut result = last();
            Rc::make_mut(&mut result.0).cause = end();
            for (make, wrap) in links.into_iter().rev() {
                let cause = wrap(result.0);
                result = make().because(cause);
            }
            result
        })
    }

    /// One link, preserving the original family independently of the enclosing signature.
    fn payload(record: Record, other: &impl Fn(Rc<dyn Any>) -> Delivery<Self>) -> Delivery<Self> {
        let Record { error, family, earlier, .. } = record;
        let error: Rc<dyn Any> = error;
        let make: Delivery<Self> =
            if error.is::<Message>() || error.is::<Parsed>() || error.is::<std::io::Error>() {
                let payload = builtin(error);

                Box::new(move || {
                    let record = Record {
                        error: payload(),
                        family,
                        text: Default::default(),
                        cause: Cause::Original,
                        earlier: vec![],
                    };

                    Self(Rc::new(record), std::marker::PhantomData)
                })
            } else {
                other(error)
            };

        if earlier.is_empty() && K::NAME == family {
            return make;
        }
        let prior = earlier
            .into_iter()
            .map(|one| one.expect_err("local worker history"))
            .collect::<Vec<_>>();

        Box::new(move || {
            let mut result = make();
            let record = Rc::make_mut(&mut result.0);
            record.family = family;
            record.earlier = prior.into_iter().map(Err).collect();
            result
        })
    }
}
