//! Copies of what holds others, and of what holds nothing.

use std::hash::Hash;
use std::rc::Rc;

use crate::apart::{Apart, ApartRc, Copies, Pointer};
use crate::{Dict, Set};

macro_rules! as_they_are {
    ($($ty:ty)*) => {$(
        impl Apart for $ty {
            const WAITS: bool = false;

            fn apart_in(&self, _: &mut Copies) -> Self {
                self.clone()
            }
        }
    )*};
}
as_they_are! { () bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 String }

#[cfg(feature = "bigint")]
as_they_are! { crate::bigint::BigInt }

impl<T: Apart> Apart for Vec<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;
    const WAITS: bool = T::WAITS;
    const LATE: bool = T::LATE;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        self.iter().map(|one| one.apart_in(copies)).collect()
    }

    fn empty() -> Option<Self> {
        Some(Self::new())
    }
}

impl<T: Apart + Hash + Eq> Apart for Set<T> {
    const GOES_ROUND: bool = T::GOES_ROUND || T::WAITS;
    const LATE: bool = T::WAITS;

    /// An item says where it goes, and for that it has to be whole.
    fn apart_in(&self, copies: &mut Copies) -> Self {
        if !T::WAITS {
            return self.iter().map(|one| one.apart_in(copies)).collect();
        }
        let items: Vec<T> = self.iter().map(|one| one.apart_in(copies)).collect();
        copies.finish();
        items.into_iter().collect()
    }

    fn empty() -> Option<Self> {
        Some(Self::new())
    }
}

/// What finds a value by a key, which has to be whole for that.
macro_rules! by_key {
    ($($ty:ident)*) => {$(
        impl<K: Apart + Hash + Eq, V: Apart> Apart for $ty<K, V> {
            const GOES_ROUND: bool = K::GOES_ROUND || V::GOES_ROUND || K::WAITS;
            const LATE: bool = K::WAITS || V::LATE;

            fn apart_in(&self, copies: &mut Copies) -> Self {
                let items = self.iter().map(|(key, one)| (key.apart_in(copies), one.apart_in(copies)));
                if !K::WAITS {
                    return items.collect();
                }
                let items: Vec<(K, V)> = items.collect();
                copies.finish();
                items.into_iter().collect()
            }

            fn empty() -> Option<Self> {
                Some(Self::new())
            }
        }
    )*};
}
/// The dict of Rust itself, which a program gets from crates.
type HashMap<K, V> = std::collections::HashMap<K, V>;
by_key! { Dict HashMap }

impl<T: Apart> Apart for Option<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;
    const WAITS: bool = T::WAITS;
    const LATE: bool = T::LATE;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        self.as_ref().map(|one| one.apart_in(copies))
    }

    fn empty() -> Option<Self> {
        Some(None)
    }
}

impl<T: Apart> Apart for Box<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;
    const WAITS: bool = T::WAITS;
    const LATE: bool = T::LATE;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        Box::new((**self).apart_in(copies))
    }

    fn empty() -> Option<Self> {
        T::empty().map(Box::new)
    }
}

impl<T: ?Sized + ApartRc> Apart for Rc<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        T::apart_rc(self, copies)
    }

    fn empty() -> Option<Self> {
        T::empty_rc()
    }
}

impl<T: Apart> ApartRc for std::cell::RefCell<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_rc(this: &Rc<Self>, copies: &mut Copies) -> Rc<Self> {
        copies.pointer(this)
    }

    fn empty_rc() -> Option<Rc<Self>> {
        T::empty().map(Pointer::begun)
    }
}

macro_rules! side_by_side {
    ($($name:ident $at:tt)*) => {
        impl<$($name: Apart),*> Apart for ($($name,)*) {
            const GOES_ROUND: bool = $($name::GOES_ROUND)||*;
            const WAITS: bool = $($name::WAITS)||*;
            const LATE: bool = $($name::LATE)||*;

            fn apart_in(&self, copies: &mut Copies) -> Self {
                ($(self.$at.apart_in(copies),)*)
            }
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
