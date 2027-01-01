//! Functions in a copy. Nobody can look into one, so the copy has the same, with all that it holds.

// A function that takes a reference of any lifetime is of another type than one that takes a certain one.
#![allow(coherence_leak_check)]

use std::rc::Rc;

use crate::{ApartRc, Copies};

/// Each argument can be a value, a shared or mutable reference, or an optional shared reference.
macro_rules! functions {
    ([$($done:tt)*]) => {
        functions!(@write [$($done)*]);
    };
    ([$($done:tt)*] $name:ident $($rest:ident)*) => {
        functions!([$($done)* ($name: 'static: $name)] $($rest)*);
        functions!([$($done)* ($name: ?Sized: &$name)] $($rest)*);
        functions!([$($done)* ($name: ?Sized: &mut $name)] $($rest)*);
        functions!([$($done)* ($name: ?Sized: Option<&$name>)] $($rest)*);
    };

    (@write [$(($name:ident: $can:tt $($more:ident)?: $($ty:tt)+))*]) => {
        impl<$($name: $can $($more)? + 'static,)* Out: 'static> ApartRc for dyn Fn($($($ty)+),*) -> Out {
            const GOES_ROUND: bool = false;

            fn apart_rc(this: &Rc<Self>, _: &mut Copies) -> Rc<Self> {
                this.clone()
            }
        }
    };
}
functions!([]);
functions!([] A);
functions!([] A B);
functions!([] A B C);
functions!([] A B C D);
