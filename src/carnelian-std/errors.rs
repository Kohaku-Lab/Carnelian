//! Errors in the place of one above them. That one has the whole error inside, beside what it holds itself.
//!
//! - `error_family!`: what every kind of an error does, once in the file of that error
//! - `error_kind!`: an error that is a kind of another one

/// Defines what every kind of an error does, and how that error asks the one in its place:
///
/// ```text
/// error_family! {
///     pub AppError [below] = AnyAppErrorKind: sends, history;
///     looks { fn label(&self) -> String; }
///     changes { fn add(&mut self, more: i64); }
/// }
/// ```
///
/// `below` is the field with the error inside. The words say what somebody needs of them: `sends` to another thread,
/// `history` or `local_history` for the errors before one, and `python`.
#[macro_export]
macro_rules! error_family {
    ($show:vis $above:ident [$slot:ident] = $kind:ident: sends $(, $word:ident)*; $($rest:tt)*) => {
        $crate::error_family! { @make [$show] $above $slot $kind [Send + Sync] [sends $($word)*] $($rest)* }
    };
    ($show:vis $above:ident [$slot:ident] = $kind:ident: $($word:ident),*; $($rest:tt)*) => {
        $crate::error_family! { @make [$show] $above $slot $kind ['static] [$($word)*] $($rest)* }
    };

    (@make [$show:vis] $above:ident $slot:ident $kind:ident [$($bound:tt)+] [$($word:ident)*]
        $(looks { $(fn $look:ident(&self $(, $a:ident: $at:ty)*) $(-> $ao:ty)?;)* })?
        $(changes { $(fn $change:ident(&mut self $(, $b:ident: $bt:ty)*) $(-> $bo:ty)?;)* })?
    ) => {
        /// What an error does that stands in the place of the one above it.
        #[doc(hidden)]
        #[allow(dead_code)]
        $show trait $kind: std::error::Error + $($bound)+ {
            /// The same error once more.
            fn __copied(&self) -> Box<dyn $kind>;
            /// The error with what the one above holds now.
            fn __filled(self: Box<Self>, above: &$above) -> Box<dyn $kind>;
            /// Gives the one above what this one holds now.
            fn __refill(&self, above: &mut $above);
            /// Gives the error to whoever asks for one of its type, or of one in between.
            fn __give(self: Box<Self>, into: &mut dyn std::any::Any);
            /// The error as a cause that stays on its thread.
            fn __local_cause(self: Box<Self>) -> std::rc::Rc<dyn std::error::Error>;

            $($crate::error_family! { @asks $word $kind })*
            $($(fn $look(&self $(, $a: $at)*) $(-> $ao)?;)*)?
            $($(fn $change(&mut self $(, $b: $bt)*) $(-> $bo)?;)*)?
        }

        impl Clone for Box<dyn $kind> {
            /// The same error once more.
            fn clone(&self) -> Self {
                self.as_ref().__copied()
            }
        }

        #[allow(dead_code)]
        impl $above {
            /// The error in the place of this one, with what this one holds now.
            pub(crate) fn __whole(&self) -> Option<Box<dyn $kind>> {
                self.$slot.as_ref().map(|one| one.__copied().__filled(self))
            }

            /// This one with another in its place.
            pub(crate) fn __with(mut self, one: Box<dyn $kind>) -> Self {
                self.$slot = Some(one);
                self
            }

            /// The error that this is, as a cause that stays on its thread.
            #[doc(hidden)]
            pub fn __local_cause(self) -> std::rc::Rc<dyn std::error::Error> {
                match self.__whole() {
                    Some(one) => one.__local_cause(),
                    None => std::rc::Rc::new(self),
                }
            }
            $($crate::error_family! { @has $word })*
        }
    };

    // What the words ask of every kind.
    (@asks sends $kind:ident) => {
        /// The error as a cause.
        fn __cause(self: Box<Self>) -> std::sync::Arc<dyn std::error::Error + Send + Sync>;
    };
    (@asks history $kind:ident) => { $crate::error_family! { @before $kind Prior } };
    (@asks local_history $kind:ident) => { $crate::error_family! { @before $kind LocalPrior } };
    (@asks python $kind:ident) => {
        /// What the program calls it.
        fn __name(&self) -> &'static str;
        /// The exception for it, where Python has one.
        #[cfg(feature = "python")]
        fn __raised(&self, py: pyo3::Python<'_>) -> Option<pyo3::PyErr>;
    };
    (@before $kind:ident $prior:ident) => {
        /// The errors before this one.
        fn __earlier(&self) -> &[crn::$prior];
        /// This error and those before it.
        fn __history(self: Box<Self>) -> Vec<crn::$prior>;
        /// The error with more of those before it.
        fn __during(self: Box<Self>, earlier: Vec<crn::$prior>, append: bool) -> Box<dyn $kind>;
    };

    (@has sends) => {
        /// The error that this is, as a cause.
        #[doc(hidden)]
        pub fn __cause(self) -> std::sync::Arc<dyn std::error::Error + Send + Sync> {
            match self.__whole() {
                Some(one) => one.__cause(),
                None => std::sync::Arc::new(self),
            }
        }
    };
    (@has $word:ident) => {};
}

/// Says that an error is a kind of another one:
///
/// ```text
/// error_kind! {
///     ConfigError "ConfigError": sends, history;
///     in AppError = AnyAppErrorKind { code }, OtherError;
///     looks { fn label(&self) -> String; }
///     changes { fn add(&mut self, more: i64); }
/// }
/// ```
///
/// Behind the nearest error above stand the fields that it has, and then the errors further above. One that others are a
/// kind of has the field for these behind its name, as in `ConfigError [below]`. The words are those of `error_family!`,
/// and `exported` for an error that Python has.
#[macro_export]
macro_rules! error_kind {
    ($exact:ident $written:literal: $($rest:tt)*) => {
        $crate::error_kind! { @make $exact [] $written $($rest)* }
    };
    ($exact:ident [$slot:ident] $written:literal: $($rest:tt)*) => {
        $crate::error_kind! { @make $exact [$slot] $written $($rest)* }
    };

    (@make $exact:ident $slot:tt $written:literal $($word:ident),*;
        in $above:ty = $kind:path { $($field:ident),* } $(, $other:ty)*;
        $(looks { $(fn $look:ident(&self $(, $a:ident: $at:ty)*) $(-> $ao:ty)?;)* })?
        $(changes { $(fn $change:ident(&mut self $(, $b:ident: $bt:ty)*) $(-> $bo:ty)?;)* })?
    ) => {
        impl From<$exact> for $above {
            /// The error in the place of the one above it.
            fn from(one: $exact) -> Self {
                Self::new($(one.$field.clone()),*).__with(Box::new(one))
            }
        }
        $(impl From<$exact> for $other {
            /// The error in the place of one further above.
            fn from(one: $exact) -> Self {
                Self::from(<$above>::from(one))
            }
        })*
        $crate::error_kind! { @found $exact $above $(, $other)* }

        impl $kind for $exact {
            /// The same error once more.
            fn __copied(&self) -> Box<dyn $kind> {
                Box::new(self.clone())
            }
            /// The error with what the one above holds now.
            #[allow(unused_mut, unused_variables)]
            fn __filled(mut self: Box<Self>, above: &$above) -> Box<dyn $kind> {
                $(self.$field = above.$field.clone();)*
                self
            }
            /// Gives the one above what this one holds now.
            #[allow(unused_variables)]
            fn __refill(&self, above: &mut $above) {
                $(above.$field = self.$field.clone();)*
            }
            /// Gives the error to whoever asks for it, or asks the one in its place.
            fn __give(self: Box<Self>, into: &mut dyn std::any::Any) {
                if let Some(found) = into.downcast_mut::<Option<$exact>>() {
                    *found = Some(*self);
                    return;
                }
                $crate::error_kind! { @inside $slot self one { one.__give(into) } }
            }
            /// The error as a cause that stays on its thread.
            fn __local_cause(self: Box<Self>) -> std::rc::Rc<dyn std::error::Error> {
                $crate::error_kind! { @inside $slot self one { return one.__local_cause() } }
                std::rc::Rc::new(*self)
            }

            $($crate::error_kind! { @does $word $exact $slot $written [$kind] })*
            $($(fn $look(&self $(, $a: $at)*) $(-> $ao)? {
                $exact::$look(self $(, $a)*)
            })*)?
            $($(fn $change(&mut self $(, $b: $bt)*) $(-> $bo)? {
                $exact::$change(self $(, $b)*)
            })*)?
        }
    };

    // How the error is found in one above it.
    (@found $exact:ident $($above:ty),*) => {
        $(impl TryFrom<$above> for $exact {
            /// The error above, which it is otherwise.
            type Error = $above;

            /// The error, or the one above it again if that is another one.
            fn try_from(one: $above) -> Result<Self, $above> {
                let mut found: Option<Self> = None;
                if let Some(below) = one.__whole() {
                    below.__give(&mut found);
                }
                found.ok_or(one)
            }
        })*
    };

    // What is done with the error in the place of this one, if there can be one.
    (@inside [] $me:tt $one:ident $lines:block) => {};
    (@inside [$slot:ident] $me:tt $one:ident $lines:block) => {
        if let Some($one) = $me.__whole() $lines
    };

    // What the words ask of it.
    (@does sends $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// The error as a cause.
        fn __cause(self: Box<Self>) -> std::sync::Arc<dyn std::error::Error + Send + Sync> {
            $crate::error_kind! { @inside $slot self one { return one.__cause() } }
            std::sync::Arc::new(*self)
        }
    };
    (@does history $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @before $exact $slot $kind Prior }
    };
    (@does local_history $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @before $exact $slot $kind LocalPrior }
    };
    (@before $exact:ident $slot:tt [$kind:path] $prior:ident) => {
        /// The errors before this one.
        fn __earlier(&self) -> &[crn::$prior] {
            $crate::error_kind! { @place $slot self one { return one.__earlier() } }
            &self.__prior
        }
        /// This error and those before it.
        fn __history(self: Box<Self>) -> Vec<crn::$prior> {
            $exact::__history(*self)
        }
        /// The error with more of those before it.
        fn __during(self: Box<Self>, earlier: Vec<crn::$prior>, append: bool) -> Box<dyn $kind> {
            Box::new($exact::__during(*self, earlier, append))
        }
    };
    (@place [] $me:tt $one:ident $lines:block) => {};
    (@place [$slot:ident] $me:tt $one:ident $lines:block) => {
        if let Some($one) = &$me.$slot $lines
    };

    (@does python $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @named $slot $written }
        /// The exception for it, where Python has one.
        #[cfg(feature = "python")]
        #[allow(unused_variables)]
        fn __raised(&self, py: pyo3::Python<'_>) -> Option<pyo3::PyErr> {
            $crate::error_kind! { @inside $slot self one { return one.__raised(py) } }
            None
        }
    };
    (@does exported $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @named $slot $written }
        /// The exception for it, where Python has one.
        #[cfg(feature = "python")]
        fn __raised(&self, py: pyo3::Python<'_>) -> Option<pyo3::PyErr> {
            Some(python::raised(py, self))
        }
    };
    (@named $slot:tt $written:literal) => {
        /// What the program calls it.
        fn __name(&self) -> &'static str {
            $crate::error_kind! { @place $slot self one { return one.__name() } }
            $written
        }
    };
}
