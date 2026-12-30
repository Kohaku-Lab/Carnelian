//! A name for the value inside an occupied optional position.

use crate::own::{At, Changing, Looking, Trail};

/// The same registered position, narrowed to the value it contains.
#[derive(Clone, Debug)]
pub struct Present<P>(P);

impl<P> Present<P> {
    /// Names a present value, or stops at the line that needs it.
    pub fn new<T>(place: P, line: &str) -> Self
    where
        P: At<Option<T>>,
    {
        if place.borrow().is_none() {
            panic!("{line}: there is nothing here");
        }
        Self(place)
    }
}

impl<P: At<Option<T>>, T> At<T> for Present<P> {
    fn borrow(&self) -> Looking<'_, T> {
        Looking::map(self.0.borrow(), |one| one.as_ref().unwrap())
    }

    fn borrow_mut(&self) -> Changing<'_, T> {
        Changing::map(self.0.borrow_mut(), |one| one.as_mut().unwrap())
    }

    fn trail(&self) -> Option<Trail<'_>> {
        self.0.trail()
    }
}
