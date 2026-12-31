//! A pointer that Python has, too. All but the place needs a thread that is attached.

use std::rc::Rc;

use crate::own::guards::{Changing, Looking};
use crate::own::kin::{Handle, Within};
use crate::own::parts::Trail;
use crate::shared::python::{require, still, Pointer};

impl<K: ?Sized> Handle<K> for Pointer<K> {
    #[inline]
    fn wrap(counted: Rc<K>) -> Self {
        Pointer::from_rc(counted)
    }

    #[inline]
    fn counted(&self) -> Rc<K> {
        require();
        self.rc().clone()
    }

    #[inline]
    fn into_counted(self) -> Rc<K> {
        require();
        self.into_rc()
    }

    #[inline]
    fn place(&self) -> *const () {
        Rc::as_ptr(self.rc()).cast()
    }

    #[inline]
    fn looking<T>(&self) -> Looking<'_, T>
    where
        K: Within<T>,
    {
        require();
        let value = self.rc().look();
        Looking::shared(value.unwrap_or_else(|_| still("being changed")))
    }

    #[inline]
    fn changing<T>(&self) -> Changing<'_, T>
    where
        K: Within<T>,
    {
        require();
        let value = self.rc().change();
        Changing::shared(value.unwrap_or_else(|_| still("borrowed")))
    }

    #[inline]
    fn way<T>(&self) -> Option<Trail<'_>>
    where
        K: Within<T>,
    {
        // Where the names are does not change. Whoever looks at them is asked then.
        self.rc().way().map(Trail::shared)
    }
}
