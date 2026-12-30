//! Names for what stands right in a field.

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::parts::item::named;
use crate::own::parts::names::{Number, Step, Trail};

/// A name for what is in a field of the object at `of`.
#[derive(Debug)]
pub struct Field<O: At<S>, S, T> {
    of: O,
    look: fn(&S) -> &T,
    change: fn(&mut S) -> &mut T,
    number: Number,
}

impl<O: At<S>, S, T> Field<O, S, T> {
    /// A name for the field `name`, which `look` and `change` give.
    #[inline]
    pub fn new(
        of: O,
        name: &'static str,
        look: fn(&S) -> &T,
        change: fn(&mut S) -> &mut T,
    ) -> Self {
        // While something else is about to be put there, this stops.
        drop(of.borrow());

        let number = named(of.trail()).name(Step::Field(name));
        Self { of, look, change, number }
    }
}

impl<O: At<S>, S, T> At<T> for Field<O, S, T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        Looking::map(self.of.borrow(), self.look)
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        Changing::map(self.of.borrow_mut(), self.change)
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        self.of.trail().map(|trail| trail.at(self.number))
    }
}

impl<O: At<S> + Clone, S, T> Clone for Field<O, S, T> {
    #[inline]
    fn clone(&self) -> Self {
        let of = self.of.clone();
        named(self.of.trail()).again(self.number);
        Self { of, ..*self }
    }
}

impl<O: At<S>, S, T> Drop for Field<O, S, T> {
    #[inline]
    fn drop(&mut self) {
        // Who is elsewhere leaves the name there, and what it stands for never moves.
        if let Some(trail) = self.of.trail() {
            trail.done(self.number);
        }
    }
}
