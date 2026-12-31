//! The handle that may lead to an object of any kind of a class.

/// Defines `Kin`, the handle for any kind of a class, and says which cell each handle for one class has.
#[macro_export]
macro_rules! handles {
    ($($handle:ident of $cell:ident),*) => {
        pub use $crate::own::kin;

        /// A handle to an object of a class or of one below it.
        pub struct Kin<K: ?Sized, T>(pub(super) kin::Open<Counted<K>, K, T>);

        impl<K: ?Sized, T> Clone for Kin<K, T> {
            fn clone(&self) -> Self {
                Self(self.0.clone())
            }
        }

        impl<K: ?Sized, T> std::ops::Deref for Kin<K, T> {
            type Target = kin::Open<Counted<K>, K, T>;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl<K: ?Sized + kin::Within<T>, T: std::fmt::Debug> std::fmt::Debug for Kin<K, T> {
            fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(&*self.0.borrow(), out)
            }
        }

        impl<K: ?Sized + 'static, T: 'static> kin::Asks for Kin<K, T> {
            type Kind = K;

            fn ask(&self) -> std::rc::Rc<K> {
                self.0.cell()
            }
        }

        impl<K: ?Sized + 'static, T: 'static> kin::Opened for Kin<K, T> {
            fn opened(cell: std::rc::Rc<K>) -> Self {
                Self(kin::Open::new(cell))
            }
        }

        impl<K: ?Sized + kin::Member, T: 'static> kin::Handled for Kin<K, T> {
            type Data = T;

            fn member(&self) -> std::rc::Rc<dyn kin::Member> {
                self.0.cell().member()
            }

            fn into_member(self) -> std::rc::Rc<dyn kin::Member> {
                self.0.into_cell().member()
            }

            fn place(&self) -> *const () {
                self.0.place()
            }
        }

        impl<K: ?Sized + kin::Member, T: 'static> PartialEq for Kin<K, T> {
            /// An object is equal to itself in a collection.
            fn eq(&self, other: &Self) -> bool {
                kin::place(self) == kin::place(other) || kin::equal(self, other)
            }
        }

        impl<K: ?Sized + kin::Member, T: 'static> Eq for Kin<K, T> {}

        impl<K: ?Sized + kin::Within<T>, T: 'static> $crate::own::At<T> for Kin<K, T> {
            fn borrow(&self) -> $crate::own::Looking<'_, T> {
                self.0.borrow()
            }

            fn borrow_mut(&self) -> $crate::own::Changing<'_, T> {
                self.0.borrow_mut()
            }

            fn trail(&self) -> Option<$crate::own::Trail<'_>> {
                self.0.trail()
            }

            fn whole(&self) -> Option<&dyn std::any::Any> {
                Some(self)
            }
        }

        impl<K: ?Sized + kin::Member, T: 'static> $crate::Apart for Kin<K, T> {
            /// What is below may lead back to this.
            const GOES_ROUND: bool = true;

            fn apart_in(&self, copies: &mut $crate::Copies) -> Self {
                let mut found: Option<Self> = None;
                kin::Handled::member(self).copy(copies).give(&mut found);
                found.expect("a copy is of the same class")
            }
        }

        impl<K: ?Sized + kin::Member, T: 'static> $crate::ToJson for Kin<K, T> {
            fn to_json(&self, out: &mut $crate::JsonWriter) {
                kin::Handled::member(self).json(out);
            }
        }

        $(
            impl<T: kin::Class<Exact = Self>> kin::Handled for $handle<T> {
                type Data = T;

                fn member(&self) -> std::rc::Rc<dyn kin::Member> {
                    kin::Handle::counted(&self.0)
                }

                fn into_member(self) -> std::rc::Rc<dyn kin::Member> {
                    kin::Handle::into_counted(self.0)
                }

                fn place(&self) -> *const () {
                    kin::Handle::place(&self.0)
                }
            }

            impl<T: kin::Class<Exact = Self>> kin::Exact for $handle<T> {
                type Cell = $cell<T>;

                fn of_cell(cell: std::rc::Rc<Self::Cell>) -> Self {
                    Self(kin::Handle::wrap(cell))
                }

                fn into_cell(self) -> std::rc::Rc<Self::Cell> {
                    kin::Handle::into_counted(self.0)
                }
            }
        )*
    };
}
