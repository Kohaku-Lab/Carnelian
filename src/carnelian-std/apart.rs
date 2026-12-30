//! Copies that have nothing in common with what they were made of.

use std::rc::Rc;

/// A type that can make an independent copy behind a shared pointer, even when unsized.
pub trait ApartRc {
    /// A pointer to an independent copy of the value.
    fn apart_rc(&self) -> Rc<Self>;
}

/// What can be copied with everything in it.
pub trait Apart {
    /// The copy.
    fn apart(&self) -> Self;
}

macro_rules! as_they_are {
    ($($ty:ty)*) => { $(impl Apart for $ty { fn apart(&self) -> Self { self.clone() } })* };
}
as_they_are! { () bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 String }

#[cfg(feature = "bigint")]
as_they_are! { crate::bigint::BigInt }

impl<T: Apart> Apart for Vec<T> {
    fn apart(&self) -> Self {
        self.iter().map(Apart::apart).collect()
    }
}

impl<T: Apart> Apart for Option<T> {
    fn apart(&self) -> Self {
        self.as_ref().map(Apart::apart)
    }
}

impl<T: Apart> Apart for Box<T> {
    fn apart(&self) -> Self {
        Box::new((**self).apart())
    }
}

impl<T: Apart> ApartRc for std::cell::RefCell<T> {
    fn apart_rc(&self) -> Rc<Self> {
        Rc::new(Self::new(self.borrow().apart()))
    }
}

impl<T: ?Sized + ApartRc> Apart for Rc<T> {
    fn apart(&self) -> Self {
        self.as_ref().apart_rc()
    }
}

impl<K: Apart + std::hash::Hash + Eq, V: Apart> Apart for std::collections::HashMap<K, V> {
    fn apart(&self) -> Self {
        self.iter().map(|(key, value)| (key.apart(), value.apart())).collect()
    }
}

impl<K: Apart + std::hash::Hash + Eq, V: Apart> Apart for crate::Dict<K, V> {
    fn apart(&self) -> Self {
        self.iter().map(|(key, value)| (key.apart(), value.apart())).collect()
    }
}

impl<T: Apart + std::hash::Hash + Eq> Apart for crate::Set<T> {
    fn apart(&self) -> Self {
        self.iter().map(Apart::apart).collect()
    }
}

macro_rules! side_by_side {
    ($($name:ident $at:tt)*) => {
        impl<$($name: Apart),*> Apart for ($($name,)*) {
            fn apart(&self) -> Self { ($(self.$at.apart(),)*) }
        }
    };
}
side_by_side! { A 0 }
side_by_side! { A 0 B 1 }
side_by_side! { A 0 B 1 C 2 }
side_by_side! { A 0 B 1 C 2 D 3 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 G 6 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 }
