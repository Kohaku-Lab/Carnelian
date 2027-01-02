//! What every kind of a class does.

/// Defines what every kind of a class does, and the handle that asks an object for it. The class is a kind of itself:
///
/// ```text
/// family! {
///     pub AnimalRef = AnyAnimalKind of Animal, AnimalSelf { pub fn sound(&self) -> String; }
/// }
/// ```
///
/// After the handle for the class alone may stand `in` with what every kind of the class above does. Behind a colon come
/// `crosses` for objects that go between threads, `row` for those written as rows, and `equal` or `equal_anywhere` for
/// how two are compared. A method that ends in `= value` belongs to the class and not to the object. Behind the methods
/// stand those that wait, `async { .. }`, those of traits, `for Rule { .. }`, and what the handle asks of a class above,
/// `from AnyThingKind { .. }`.
#[macro_export]
macro_rules! family {
    (
        $(#[$doc:meta])*
        $vis:vis $handle:ident = $kind:ident of $data:ident, $exact:ident
        $(, in $above:path)* $(: $($how:ident),+)? {
            $($show:vis fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*)
                $(-> $out:ty)? $(= $value:expr)?;)*
        }
        $(async {
            $($wait_show:vis fn $wait:ident <$a:lifetime> (&self $(, $wait_arg:ident: $wait_ty:ty)*)
                -> $wait_out:ty $(= $wait_value:expr)?;)*
        })?
        $(for $of:path {
            $(fn $also:ident $(<$also_life:lifetime>)? (&self $(, $also_arg:ident: $also_ty:ty)*) $(-> $also_out:ty)?;)*
        })*
        $(async for $wait_of:path {
            $(fn $both:ident <$both_life:lifetime> (&self $(, $both_arg:ident: $both_ty:ty)*) -> $both_out:ty;)*
        })*
        $(from $upper:path { $($asked:tt)* } $(async { $($asked_wait:tt)* })?)*
    ) => {
        $(#[$doc])*
        #[doc(hidden)]
        #[allow(private_interfaces, private_bounds, non_snake_case, non_camel_case_types)]
        $vis trait $kind: $crate::own::kin::Member + $crate::own::kin::Within<$data> $(+ $above)* {
            $(fn $name $(<$life>)? (self: std::rc::Rc<Self> $(, $arg: $ty)*) $(-> $out)?;)*
            $($(fn $wait<$a>(self: std::rc::Rc<Self> $(, $wait_arg: $wait_ty)*)
                -> std::pin::Pin<Box<dyn std::future::Future<Output = $wait_out> + $a>>;)*)?
            $($(fn $also $(<$also_life>)? (self: std::rc::Rc<Self> $(, $also_arg: $also_ty)*) $(-> $also_out)?;)*)*
            $($(fn $both<$both_life>(self: std::rc::Rc<Self> $(, $both_arg: $both_ty)*)
                -> std::pin::Pin<Box<dyn std::future::Future<Output = $both_out> + $both_life>>;)*)*
        }

        /// A handle to an object of the class or of one below it.
        #[allow(non_camel_case_types)]
        $vis type $handle = crn::Kin<dyn $kind, $data>;

        $crate::family! {
            @asks $handle $kind;
            $($show fn $name $(<$life>)? (&self $(, $arg: $ty)*) $(-> $out)? $(= $value)?;)*
        }
        $($crate::family! {
            @waits $handle $kind;
            $($wait_show fn $wait<$a>(&self $(, $wait_arg: $wait_ty)*) -> $wait_out $(= $wait_value)?;)*
        })?
        $(
            $crate::family! { @asks $handle $upper; $($asked)* }
            $($crate::family! { @waits $handle $upper; $($asked_wait)* })?
        )*

        $(#[allow(non_snake_case)]
        impl $of for $handle {
            $(fn $also $(<$also_life>)? (&self $(, $also_arg: $also_ty)*) $(-> $also_out)? {
                $kind::$also($crate::own::kin::ask(self) $(, $also_arg)*)
            })*
        })*
        $(#[allow(non_snake_case)]
        impl $wait_of for $handle {
            $(async fn $both<$both_life>(&self $(, $both_arg: $both_ty)*) -> $both_out {
                $kind::$both($crate::own::kin::ask(self) $(, $both_arg)*).await
            })*
        })*

        #[allow(non_snake_case)]
        impl $kind for <$exact as $crate::own::kin::Exact>::Cell {
            $crate::kind! {
                @methods [$exact]
                $($show fn $name $(<$life>)? (&self $(, $arg: $ty)*) $(-> $out)? $(= $value)?;)*
            }
            $($crate::kind! {
                @waits [$exact]
                $($wait_show fn $wait<$a>(&self $(, $wait_arg: $wait_ty)*) -> $wait_out $(= $wait_value)?;)*
            })?
            $($crate::kind! {
                @also [$exact] $of;
                $(fn $also $(<$also_life>)? (&self $(, $also_arg: $also_ty)*) $(-> $also_out)?;)*
            })*
            $($crate::kind! {
                @both [$exact] $wait_of;
                $(fn $both<$both_life>(&self $(, $both_arg: $both_ty)*) -> $both_out;)*
            })*
        }

        impl From<$exact> for $handle {
            fn from(one: $exact) -> Self {
                <Self as $crate::own::kin::Opened>::opened($crate::own::kin::Exact::into_cell(one))
            }
        }

        impl From<$data> for $handle {
            fn from(data: $data) -> Self {
                $exact::from(data).into()
            }
        }

        $($($crate::family! { @$how $handle $kind $data $exact })+)?
    };

    // The methods of the handle.
    (@asks $handle:ident $kind:path; $(
        $show:vis fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*)
        $(-> $out:ty)? $(= $value:expr)?;
    )*) => {
        #[allow(dead_code, non_snake_case)]
        impl $handle {
            $($crate::family! {
                @ask $handle $kind; $show fn $name $(<$life>)? (&self $(, $arg: $ty)*) $(-> $out)? $(= $value)?;
            })*
        }
    };
    (@ask $handle:ident $kind:path;
        $show:vis fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*) $(-> $out:ty)?;
    ) => {
        $show fn $name $(<$life>)? (&self $(, $arg: $ty)*) $(-> $out)? {
            <<$handle as $crate::own::kin::Asks>::Kind as $kind>::$name($crate::own::kin::ask(self) $(, $arg)*)
        }
    };
    (@ask $handle:ident $kind:path;
        $show:vis fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*) $(-> $out:ty)? = $value:expr;
    ) => {};
    (@waits $handle:ident $kind:path; $(
        $show:vis fn $name:ident <$life:lifetime> (&self $(, $arg:ident: $ty:ty)*) -> $out:ty $(= $value:expr)?;
    )*) => {
        #[allow(dead_code, non_snake_case)]
        impl $handle {
            $($crate::family! {
                @wait $handle $kind; $show fn $name<$life>(&self $(, $arg: $ty)*) -> $out $(= $value)?;
            })*
        }
    };
    (@wait $handle:ident $kind:path;
        $show:vis fn $name:ident <$life:lifetime> (&self $(, $arg:ident: $ty:ty)*) -> $out:ty;
    ) => {
        $show async fn $name<$life>(&self $(, $arg: $ty)*) -> $out {
            <<$handle as $crate::own::kin::Asks>::Kind as $kind>::$name($crate::own::kin::ask(self) $(, $arg)*).await
        }
    };
    (@wait $handle:ident $kind:path;
        $show:vis fn $name:ident <$life:lifetime> (&self $(, $arg:ident: $ty:ty)*) -> $out:ty = $value:expr;
    ) => {};

    (@crosses $handle:ident $kind:ident $data:ident $exact:ident) => {
        // SAFETY: the trait asks for `Crosses`, so that no kind has anything that stays on one thread.
        unsafe impl crn::Content for dyn $kind {
            /// The data of the class above.
            type Inner = $data;
        }
    };

    (@row $handle:ident $kind:ident $data:ident $exact:ident) => {
        impl $crate::ToCsv for $handle {
            const HEADER: &'static [&'static str] = <$exact as $crate::ToCsv>::HEADER;

            fn to_csv(&self, out: &mut $crate::CsvWriter) {
                $crate::own::kin::Handled::member(self).row(Self::HEADER, out);
            }
        }
    };

    (@equal $handle:ident $kind:ident $data:ident $exact:ident) => {
        impl $crate::own::kin::Anywhere for $handle {
            fn same_at(one: &dyn $crate::own::At<$data>, other: &dyn $crate::own::At<$data>) -> bool {
                use $crate::own::kin::{at, of};
                match (at::<$handle>(one), at::<$handle>(other)) {
                    (Some(a), Some(b)) => a == b,
                    (Some(a), None) | (None, Some(a)) if of::<$exact>(a).is_none() => false,
                    _ => *one.borrow() == *other.borrow(),
                }
            }
        }
    };

    (@equal_anywhere $handle:ident $kind:ident $data:ident $exact:ident) => {
        impl $crate::own::kin::Anywhere for $handle {
            fn same_at(one: &dyn $crate::own::At<$data>, other: &dyn $crate::own::At<$data>) -> bool {
                use $crate::own::kin::{at, of};
                match (at::<$handle>(one), at::<$handle>(other)) {
                    (Some(a), Some(b)) => a == b,
                    (Some(a), None) => a.equals(other),
                    (None, Some(b)) if of::<$exact>(b).is_none() => b.equals(one),
                    _ => $data::equals(one, other),
                }
            }
        }
    };
}
