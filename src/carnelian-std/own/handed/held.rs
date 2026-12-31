//! What an object of Python stands for: a thing of its own, a part of another one, or nothing any more.

use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::handed::place::{ended, Place};
use crate::own::handed::Whole;
use crate::own::parts::{Ends, Spot, Trail};
use crate::shared::python::require;

/// What one object of Python stands for now.
pub(super) enum State<W: Whole> {
    Whole(W),
    Place(Place<W::Inside>),
    /// Nothing, and what somebody hears who uses it.
    Gone(Box<str>),
}

/// The inside of an object of Python. When its thing goes into another one, it goes on to stand for it there.
pub struct Held<W: Whole>(Arc<Mutex<State<W>>>);

impl<W: Whole> Clone for Held<W> {
    /// The inside of the same object.
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// What it stands for. No code of Python runs, and nothing stops, while this is there.
fn state<W: Whole>(of: &Mutex<State<W>>) -> MutexGuard<'_, State<W>> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<W: Whole> Ends for Mutex<State<W>> {
    fn stands(&self) -> Option<Spot> {
        match &*state(self) {
            State::Place(place) => place.trail().map(Trail::spot),
            _ => None,
        }
    }

    fn end(&self, what: &str) {
        let mut now = state(self);
        let State::Place(place) = &*now else { return };
        let before = place.trail().and_then(Trail::moved);
        let gone = State::Gone(ended(before.as_deref().unwrap_or(what)).into());

        // What the name held goes when nobody looks at this any more.
        let old = std::mem::replace(&mut *now, gone);
        drop(now);
        drop(old);
    }
}

impl<W: Whole> Held<W> {
    /// An object for a thing of its own.
    pub fn whole(one: W) -> Self {
        Self(Arc::new(Mutex::new(State::Whole(one))))
    }

    /// An object for a part, which has a new name.
    pub fn part(name: impl At<W::Inside> + Send + Sync + 'static) -> Self {
        let one = Self(Arc::new(Mutex::new(State::Place(Place::new(name)))));
        one.note();
        one
    }

    /// Tells the thing around the part that this stands for it.
    fn note(&self) {
        let cell: Arc<dyn Ends> = self.0.clone();
        if let State::Place(place) = &*state(&self.0) {
            if let Some(trail) = place.trail() {
                trail.note(Arc::downgrade(&cell));
            }
        }
    }

    /// What it stands for now, or what to say when that is nothing. A thread that is not attached stops before it
    /// looks: nobody gets another holder while something moves.
    pub fn fixed(&self) -> Result<Fixed<W>, String> {
        require();
        match &*state(&self.0) {
            State::Whole(one) => Ok(Fixed(Now::Whole(one.clone()))),
            State::Place(one) => match one.trail().and_then(Trail::moved) {
                Some(what) => Err(ended(&what)),
                None => Ok(Fixed(Now::Place(one.clone()))),
            },
            State::Gone(why) => Err(why.to_string()),
        }
    }

    /// Whether it stands for this place already.
    pub fn stands_at(&self, place: &dyn At<W::Inside>) -> bool {
        self.with(|state| match (state, place.trail()) {
            (State::Place(one), Some(place)) => one.trail().is_some_and(|one| one.is_at(place)),
            _ => false,
        })
    }

    /// Looks at what it stands for, without another holder.
    pub(super) fn with<R>(&self, look: impl FnOnce(&State<W>) -> R) -> R {
        look(&state(&self.0))
    }

    /// Takes what it stands for, and leaves what somebody hears from now on.
    pub(super) fn leave(&self, why: String) -> State<W> {
        std::mem::replace(&mut *state(&self.0), State::Gone(why.into()))
    }

    /// Stands from now on for the part of a new name.
    pub fn becomes(&self, name: impl At<W::Inside> + Send + Sync + 'static) {
        let place = State::Place(Place::new(name));
        let old = std::mem::replace(&mut *state(&self.0), place);
        self.note();
        drop(old);
    }
}

/// What an object stood for at the beginning of a call. It stays the same thing, whatever becomes of the object.
pub struct Fixed<W: Whole>(Now<W>);

/// The two kinds of it.
enum Now<W: Whole> {
    Whole(W),
    Place(Place<W::Inside>),
}

impl<W: Whole> Clone for Fixed<W> {
    fn clone(&self) -> Self {
        match &self.0 {
            Now::Whole(one) => Self(Now::Whole(one.clone())),
            Now::Place(one) => Self(Now::Place(one.clone())),
        }
    }
}

impl<W: Whole> Fixed<W> {
    /// The pointer to a thing that stands alone. A part has none.
    pub fn pointer(&self) -> Option<&W> {
        match &self.0 {
            Now::Whole(one) => Some(one),
            Now::Place(_) => None,
        }
    }

    /// Whether both are the same thing at the same place.
    pub fn is_at(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Now::Whole(one), Now::Whole(other)) => one.spot() == other.spot(),
            (Now::Place(one), Now::Place(other)) => {
                one.trail().zip(other.trail()).is_some_and(|(one, other)| one.is_at(other))
            }
            _ => false,
        }
    }

    /// The same for a call, which keeps the part in its place until it is over.
    pub fn pinned(self) -> Pinned<W> {
        if let Some(trail) = self.trail() {
            trail.pin(true);
        }
        Pinned(self)
    }
}

impl<W: Whole> At<W::Inside> for Fixed<W> {
    #[inline]
    fn borrow(&self) -> Looking<'_, W::Inside> {
        match &self.0 {
            Now::Whole(one) => one.borrow(),
            Now::Place(one) => one.borrow(),
        }
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, W::Inside> {
        match &self.0 {
            Now::Whole(one) => one.borrow_mut(),
            Now::Place(one) => one.borrow_mut(),
        }
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        match &self.0 {
            Now::Whole(one) => one.trail(),
            Now::Place(one) => one.trail(),
        }
    }
}

/// An argument of a call. What would move it stops, as if it had a name of Carnelian.
pub struct Pinned<W: Whole>(Fixed<W>);

impl<W: Whole> Deref for Pinned<W> {
    type Target = Fixed<W>;

    fn deref(&self) -> &Fixed<W> {
        &self.0
    }
}

impl<W: Whole> Drop for Pinned<W> {
    fn drop(&mut self) {
        if let Some(trail) = self.0.trail() {
            trail.pin(false);
        }
    }
}
