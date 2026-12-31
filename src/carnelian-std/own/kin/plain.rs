//! A pointer of one thread.

use std::rc::Rc;

use crate::own::guards::{changing, looking, Changing, Looking};
use crate::own::kin::{Handle, Within};
use crate::own::parts::Trail;

impl<K: ?Sized> Handle<K> for Rc<K> {
    #[inline]
    fn wrap(counted: Rc<K>) -> Self {
        counted
    }

    #[inline]
    fn counted(&self) -> Rc<K> {
        self.clone()
    }

    #[inline]
    fn into_counted(self) -> Rc<K> {
        self
    }

    #[inline]
    fn place(&self) -> *const () {
        Rc::as_ptr(self).cast()
    }

    #[inline]
    fn looking<T>(&self) -> Looking<'_, T>
    where
        K: Within<T>,
    {
        looking((**self).look().unwrap_or_else(|_| panic!("already mutably borrowed")))
    }

    #[inline]
    fn changing<T>(&self) -> Changing<'_, T>
    where
        K: Within<T>,
    {
        changing((**self).change().unwrap_or_else(|_| panic!("already borrowed")))
    }

    #[inline]
    fn way<T>(&self) -> Option<Trail<'_>>
    where
        K: Within<T>,
    {
        (**self).way()
    }
}
