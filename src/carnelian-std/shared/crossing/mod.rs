//! The way of plain data into the objects of one call, and back out of them.
//!
//! Each container has a number: first those of the arguments, then those of the result, an outer one
//! before those in it. A container that comes again is written down with its number and the first one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::shared::plain::{shared, Shared};

#[cfg(test)]
mod tests;

/// The containers that a call has met.
#[derive(Default)]
pub struct Seen {
    next: usize,
    /// The number of each object by its place, where somebody asks which ones come again.
    places: Option<HashMap<*const (), usize>>,
    again: Vec<(usize, usize)>,
}

impl Seen {
    /// Nothing met so far. `tells` says whether [`Seen::again`] is of interest.
    pub fn new(tells: bool) -> Self {
        Self { places: tells.then(HashMap::new), ..Self::default() }
    }

    /// A container that has no pointer, so that it cannot come again.
    pub fn alone<T, R>(&mut self, value: T, make: impl FnOnce(T, &mut Self) -> R) -> R {
        self.next += 1;
        make(value, self)
    }

    /// A container of an argument, behind a new pointer.
    pub fn given<T>(&mut self, make: impl FnOnce(&mut Self) -> T) -> Shared<T> {
        let number = self.next;
        self.next += 1;

        let one = shared(make(self));
        if let Some(places) = &mut self.places {
            places.insert(Rc::as_ptr(&one).cast(), number);
        }
        one
    }

    /// The data of a container in the result. One that was met before gives nothing but its number.
    ///
    /// The arguments have to be there still, so that no other object has the place of one.
    pub fn gone<T: Clone, R: Default>(
        &mut self,
        one: Shared<T>,
        make: impl FnOnce(T, &mut Self) -> R,
    ) -> R {
        let number = self.next;
        self.next += 1;

        if let Some(places) = &mut self.places {
            let first = *places.entry(Rc::as_ptr(&one).cast()).or_insert(number);
            if first != number {
                self.again.push((number, first));
                return R::default();
            }
        }

        let inside = Rc::try_unwrap(one).map(RefCell::into_inner);
        make(inside.unwrap_or_else(|one| one.borrow().clone()), self)
    }

    /// The number of each container that came again, with that of the first one.
    pub fn again(self) -> Vec<(usize, usize)> {
        self.again
    }
}

/// A container that a call changes. The caller has it back when this ends, also where the call stops.
pub struct Changed<'a, T: Default> {
    of: &'a mut T,
    now: Shared<T>,
}

impl<'a, T: Default> Changed<'a, T> {
    /// Takes what the caller has into an object.
    pub fn new(of: &'a mut T, seen: &mut Seen) -> Self {
        let now = seen.given(|_| std::mem::take(of));
        Self { of, now }
    }

    /// The object meanwhile.
    pub fn now(&self) -> &Shared<T> {
        &self.now
    }
}

impl<T: Default> Drop for Changed<'_, T> {
    fn drop(&mut self) {
        // Nothing borrows it any more. A second stop here would end the whole process.
        if let Ok(mut now) = self.now.try_borrow_mut() {
            *self.of = std::mem::take(&mut *now);
        }
    }
}
