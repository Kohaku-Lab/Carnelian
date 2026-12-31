//! Copies that have nothing in common with what they were made of.
//!
//! One copy has everything once, as the original does: what two names meant there, two names mean here,
//! and what was in itself is in itself again.
//!
//! - `copies`: which objects a copy has so far
//! - `values`: what holds others without a pointer
//! - `functions`: functions, which are the same in the copy

mod copies;
mod functions;
mod values;

#[cfg(test)]
mod tests;

use std::rc::Rc;

pub use copies::{Copies, Pointer};

/// What can be copied with everything in it.
pub trait Apart: Clone + 'static {
    /// Whether an object of this type may be in itself, or this may lead to one that is.
    const GOES_ROUND: bool = false;

    /// Whether a part of the copy may come later than the copy, so that nobody can look into it yet.
    const WAITS: bool = true;

    /// Whether something right inside has to be whole at once, so that the copy itself has to come later.
    const LATE: bool = false;

    /// The copy, as a part of a larger one that has `copies` so far.
    fn apart_in(&self, copies: &mut Copies) -> Self;

    /// The copy with nothing in it that may lead back. `finish` does the rest once others can point to it.
    fn begin(&self, copies: &mut Copies) -> Self {
        match Self::GOES_ROUND {
            true => Self::empty().unwrap_or_else(|| self.clone()),
            false => self.apart_in(copies),
        }
    }

    /// Copies what `begin` left out, and gives what puts it into the copy.
    fn finish(&self, copies: &mut Copies) -> impl FnOnce(&mut Self) {
        let made = self.rest(copies);
        move |copy| {
            if let Some(made) = made {
                *copy = made;
            }
        }
    }

    /// The whole copy, if `begin` left something out.
    fn rest(&self, copies: &mut Copies) -> Option<Self> {
        Self::GOES_ROUND.then(|| self.apart_in(copies))
    }

    /// A value with nothing in it, if there is one. It stands where the copy of something comes later.
    fn empty() -> Option<Self> {
        None
    }

    /// The copy.
    fn apart(&self) -> Self {
        Copies::whole(|copies| self.apart_in(copies))
    }
}

/// What is behind a shared pointer, even when nobody knows its size.
pub trait ApartRc: 'static {
    /// The same as for [`Apart`].
    const GOES_ROUND: bool = true;

    /// A pointer to the copy, which `copies` may have already.
    fn apart_rc(this: &Rc<Self>, copies: &mut Copies) -> Rc<Self>;

    /// A pointer to something with nothing in it, if there is such a thing.
    fn empty_rc() -> Option<Rc<Self>> {
        None
    }
}
