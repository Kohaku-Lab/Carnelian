//! A name of Python for a thing that stands right inside of another one.

use std::sync::Arc;

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::parts::{Kept, Trail};

/// A name of any way, which ends when its part moves. No name of Carnelian is the same one.
pub(super) struct Place<T>(Arc<dyn At<T> + Send + Sync>);

impl<T> Clone for Place<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Place<T> {
    /// Gives a new name to Python.
    pub(super) fn new(name: impl At<T> + Send + Sync + 'static) -> Self {
        let name = Arc::new(name);
        let kept: Arc<dyn Kept> = name.clone();
        if let Some(trail) = name.trail() {
            trail.gives_way(Arc::downgrade(&kept));
        }
        Self(name)
    }

    /// Stops when the part has moved.
    #[inline]
    fn check(&self) {
        if let Some(what) = self.0.trail().and_then(Trail::moved) {
            panic!("{}", ended(&what));
        }
    }
}

/// What somebody hears who uses a name that ended.
pub(super) fn ended(what: &str) -> String {
    format!("{what} moved what this stood for; look it up again")
}

impl<T> At<T> for Place<T> {
    #[inline]
    fn borrow(&self) -> Looking<'_, T> {
        self.check();
        self.0.borrow()
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, T> {
        self.check();
        self.0.borrow_mut()
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        self.0.trail()
    }
}
