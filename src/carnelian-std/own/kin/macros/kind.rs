//! Of which classes an object is a kind.

/// Says of which classes the objects of another one are a kind, the nearest first:
///
/// ```text
/// kind! {
///     DogRef of Dog: shown, equal;
///     in AnimalRef = AnyAnimalKind as Animal, by animal { fn sound(&self) -> String; }
/// }
/// ```
///
/// `by` is the way to the part of the object that is of that class. A class with others below it is also a kind of itself
/// by `family!`. It has its open handle behind the name, and behind `from` in each of the lines. The words say what
/// somebody asks of the objects: `shown` or `says`, `equal` or `equal_to(Handle)`, `copied`, `json`, `row` and
/// `links(field, ..)`. A method that ends in `= value` belongs to the class and not to the object.
#[macro_export]
macro_rules! kind {
    // The methods of one class above, as this class does them.
    (@methods [$exact:ident] $(
        $show:vis fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*)
        $(-> $out:ty)? $(= $value:expr)?;
    )*) => {
        $(fn $name $(<$life>)? (self: std::rc::Rc<Self> $(, $arg: $ty)*) $(-> $out)? {
            $crate::kind!(@call [$exact] self $name [$($arg),*] $($value)?)
        })*
    };
    (@waits [$exact:ident] $(
        $show:vis fn $name:ident <$life:lifetime> (&self $(, $arg:ident: $ty:ty)*)
        -> $out:ty $(= $value:expr)?;
    )*) => {
        $(fn $name<$life>(self: std::rc::Rc<Self> $(, $arg: $ty)*)
            -> std::pin::Pin<Box<dyn std::future::Future<Output = $out> + $life>>
        {
            Box::pin(async move { $crate::kind!(@wait [$exact] self $name [$($arg),*] $($value)?) })
        })*
    };
    (@also [$exact:ident] $of:path;
        $(fn $name:ident $(<$life:lifetime>)? (&self $(, $arg:ident: $ty:ty)*) $(-> $out:ty)?;
    )*) => {
        $(fn $name $(<$life>)? (self: std::rc::Rc<Self> $(, $arg: $ty)*) $(-> $out)? {
            let me = <$exact as $crate::own::kin::Exact>::of_cell(self);
            <$exact as $of>::$name(&me $(, $arg)*)
        })*
    };
    (@both [$exact:ident] $of:path;
        $(fn $name:ident <$life:lifetime> (&self $(, $arg:ident: $ty:ty)*) -> $out:ty;
    )*) => {
        $(fn $name<$life>(self: std::rc::Rc<Self> $(, $arg: $ty)*)
            -> std::pin::Pin<Box<dyn std::future::Future<Output = $out> + $life>>
        {
            Box::pin(async move {
                let me = <$exact as $crate::own::kin::Exact>::of_cell(self);
                <$exact as $of>::$name(&me $(, $arg)*).await
            })
        })*
    };
    (@call [$exact:ident] $me:tt $name:ident [$($arg:ident),*]) => {
        <$exact as $crate::own::kin::Exact>::of_cell($me).$name($($arg),*)
    };
    (@call [$exact:ident] $me:tt $name:ident [$($arg:ident),*] $value:expr) => { $value };
    (@wait [$exact:ident] $me:tt $name:ident [$($arg:ident),*]) => {
        <$exact as $crate::own::kin::Exact>::of_cell($me).$name($($arg),*).await
    };
    (@wait [$exact:ident] $me:tt $name:ident [$($arg:ident),*] $value:expr) => { $value };

    // What the object answers to what somebody asks of it.
    (@shown [$exact:ident]) => { $crate::kind! { @says [$exact] } };
    (@says [$exact:ident]) => {
        /// Adds the object to a text.
        fn write(one: $exact, out: &mut String) {
            crn::Repr::write(&one, out);
        }
    };
    (@equal [$exact:ident]) => {
        /// Compares the object with another one, whatever that is.
        fn equals(one: $exact, other: std::rc::Rc<dyn $crate::own::kin::Member>) -> bool {
            let mut found: Option<$exact> = None;
            other.give(&mut found);
            found.is_some_and(|other| one == other)
        }
    };
    (@equal_to [$exact:ident] $takes:path) => {
        /// Compares the object with another one, whatever that is.
        fn equals(one: $exact, other: std::rc::Rc<dyn $crate::own::kin::Member>) -> bool {
            let mut found: Option<$takes> = None;
            other.give(&mut found);
            found.is_some_and(|other| one.equals(&other))
        }
    };
    (@copied [$exact:ident]) => {
        /// A copy of the object.
        fn copy(one: $exact, copies: &mut $crate::Copies) -> $exact {
            $crate::Apart::apart_in(&one, copies)
        }
    };
    (@json [$exact:ident]) => {
        /// Writes the object as JSON.
        fn json(one: $exact, out: &mut $crate::JsonWriter) {
            $crate::ToJson::to_json(&one, out);
        }
    };
    (@row [$exact:ident]) => {
        /// Writes the object as a row.
        fn row(one: $exact, columns: &[&str], out: &mut $crate::CsvWriter) {
            if <$exact as $crate::ToCsv>::HEADER != columns {
                let name = <Self as $crate::own::kin::Class>::NAME;
                panic!("{name} has fields outside the columns of this table");
            }
            $crate::ToCsv::to_csv(&one, out);
        }
    };
    (@links [$exact:ident] $($($link:ident).+),+) => {
        /// Takes out what leads to more of the family.
        fn links(&mut self, out: &mut Vec<std::rc::Rc<dyn $crate::own::kin::Member>>) {
            $(out.extend(self.$($link).+.take().map($crate::own::kin::Handled::into_member));)+
        }
    };

    // What stands beside that.
    (@beside shown $exact:ident) => {
        impl crn::Repr for $exact {
            fn write(&self, out: &mut String) {
                let place = $crate::own::kin::Handled::place(self);
                $crate::Once::write_at(place, "...", out, |out| crn::Repr::write(&*self.borrow(), out));
            }
        }
    };
    (@beside $how:ident $exact:ident) => {};

    // The part of the object that is of the class above.
    (@part [$exact:ident] $data:ident $handle:path;) => {};
    (@part [$exact:ident] $data:ident $handle:path; $above:path, $($way:ident).+ $(, $own:ident)?) => {
        impl $crate::own::kin::Within<$above> for <$exact as $crate::own::kin::Exact>::Cell {
            fn look(&self) -> Result<std::cell::Ref<'_, $above>, std::cell::BorrowError> {
                let all = $crate::own::kin::Within::<$data>::look(self);
                all.map(|all| std::cell::Ref::map(all, |all| &all.$($way).+))
            }

            fn change(&self) -> Result<std::cell::RefMut<'_, $above>, std::cell::BorrowMutError> {
                let all = $crate::own::kin::Within::<$data>::change(self);
                all.map(|all| std::cell::RefMut::map(all, |all| &mut all.$($way).+))
            }

            fn way(&self) -> Option<$crate::own::Trail<'_>> {
                $crate::own::kin::Within::<$data>::way(self)
            }
        }

        $(impl From<$own> for $handle {
            /// The same object, by the handle of the class above.
            fn from(one: $own) -> Self {
                <Self as $crate::own::kin::Opened>::opened($crate::own::kin::ask(&one))
            }
        })?
    };

    (@name $data:ident) => { stringify!($data) };
    (@name $data:ident $written:literal) => { $written };

    (
        $exact:ident of $data:ident $(, $own:ident)? $(as $written:literal)? $(: $($how:ident $(($($more:tt)*))?),+)?;
        $(in $handle:path = $kind:path $(as $above:path, by $($way:ident).+ $(, from $lower:ident)?)? {
            $($method:tt)*
        }
        $(async { $($wait:tt)* })?
        $(for $of:path { $($also:tt)* })*
        $(async for $wait_of:path { $($both:tt)* })*)*
    ) => {
        impl $crate::own::kin::Class for $data {
            type Exact = $exact;
            const NAME: &'static str = $crate::kind!(@name $data $($written)?);

            fn is(class: std::any::TypeId) -> bool {
                class == std::any::TypeId::of::<$data>()
                    $($(|| class == std::any::TypeId::of::<$above>())?)*
            }

            fn give(one: $exact, into: &mut dyn std::any::Any) {
                if let Some(into) = into.downcast_mut::<Option<$exact>>() {
                    *into = Some(one);
                }
                $(else if let Some(into) = into.downcast_mut::<Option<$own>>() {
                    *into = Some(one.into());
                })?
                $(else if let Some(into) = into.downcast_mut::<Option<$handle>>() {
                    *into = Some(one.into());
                })*
            }

            $($($crate::kind! { @$how [$exact] $($($more)*)? })+)?
        }

        $($($crate::kind! { @beside $how $exact })+)?

        $(
            #[allow(non_snake_case)]
            impl $kind for <$exact as $crate::own::kin::Exact>::Cell {
                $crate::kind! { @methods [$exact] $($method)* }
                $($crate::kind! { @waits [$exact] $($wait)* })?
                $($crate::kind! { @also [$exact] $of; $($also)* })*
                $($crate::kind! { @both [$exact] $wait_of; $($both)* })*
            }

            impl From<$exact> for $handle {
                fn from(one: $exact) -> Self {
                    <Self as $crate::own::kin::Opened>::opened($crate::own::kin::Exact::into_cell(one))
                }
            }

            $crate::kind! { @part [$exact] $data $handle; $($above, $($way).+ $(, $lower)?)? }
        )*
    };
}
