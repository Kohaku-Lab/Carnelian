//! Names for the items of a list.

use std::marker::PhantomData;

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::parts::names::{Number, Step, Trail};

/// A name for an item that stands right in a list, which is at `list`.
#[derive(Debug)]
pub struct Item<O: At<Vec<T>>, T> {
    list: O,
    at: usize,
    number: Number,
    kind: PhantomData<fn() -> T>,
}

impl<O: At<Vec<T>>, T> Item<O, T> {
    /// A name for the item `at`, counted from the end when that is negative, or a stop at `line`.
    #[inline]
    pub fn new(list: O, at: i64, line: &str) -> Self {
        let len = list.borrow().len();
        let Some(place) = place(at, len) else {
            panic!("{line}: there is no item {at} in a list of {len}");
        };

        let number = named(list.trail()).name(Step::Item(place));
        Self { list, at: place, number, kind: PhantomData }
    }
}

/// The place of an item, counted from the end when `at` is negative, if there is one.
#[inline]
pub(in crate::own) fn place(at: i64, len: usize) -> Option<usize> {
    let place = if at < 0 { at + len as i64 } else { at };
    usize::try_from(place).ok().filter(|place| *place < len)
}

/// The way to a thing whose parts get names.
#[inline]
pub(in crate::own) fn named(trail: Option<Trail<'_>>) -> Trail<'_> {
    trail.expect("only a thing behind a `Root`, or one that is lent, has names for its parts")
}

impl<O: At<Vec<T>>, T> At<T> for Item<O, T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        Looking::map(self.list.borrow(), |all| &all[self.at])
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        Changing::map(self.list.borrow_mut(), |all| &mut all[self.at])
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        self.list.trail().map(|trail| trail.at(self.number))
    }
}

impl<O: At<Vec<T>> + Clone, T> Clone for Item<O, T> {
    #[inline]
    fn clone(&self) -> Self {
        let list = self.list.clone();
        named(self.list.trail()).again(self.number);
        Self { list, kind: PhantomData, ..*self }
    }
}

impl<O: At<Vec<T>>, T> Drop for Item<O, T> {
    #[inline]
    fn drop(&mut self) {
        // Who is elsewhere leaves the name there, and what it stands for never moves.
        if let Some(trail) = self.list.trail() {
            trail.done(self.number);
        }
    }
}
