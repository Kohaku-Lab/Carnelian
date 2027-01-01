//! What every kind of an error does.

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
/// `history` or `local_history` for the errors before one, `says`, `named` or `shown` for what `repr` gives: its own
/// method, its name with what it holds, or the same as its text, `copies` or `kept` for copies with everything in them, by whether the error can be copied, and
/// `python`.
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
    (@asks cause $kind:ident) => {
        /// The new cause for the error in this one's place.
        fn __replace_cause(&mut self, cause: Option<std::sync::Arc<dyn std::error::Error + Send + Sync>>);
    };
    (@asks local_cause $kind:ident) => {
        /// The new cause for a thread-local error.
        fn __replace_cause(&mut self, cause: Option<std::rc::Rc<dyn std::error::Error>>);
    };
    (@asks sends $kind:ident) => {
        /// The error as a cause.
        fn __cause(self: Box<Self>) -> std::sync::Arc<dyn std::error::Error + Send + Sync>;
    };
    (@asks history $kind:ident) => { $crate::error_family! { @before $kind Prior } };
    (@asks local_history $kind:ident) => { $crate::error_family! { @before $kind LocalPrior } };
    (@asks kept $kind:ident) => { $crate::error_family! { @asks copies $kind } };
    (@asks copies $kind:ident) => {
        /// A copy that has nothing in common with it.
        fn __apart(&self, copies: &mut $crate::Copies) -> Box<dyn $kind>;
    };
    (@asks named $kind:ident) => { $crate::error_family! { @asks shown $kind } };
    (@asks says $kind:ident) => { $crate::error_family! { @asks shown $kind } };
    (@asks shown $kind:ident) => {
        /// What `repr` gives.
        fn __repr(&self) -> String;
    };
    (@asks python $kind:ident) => {
        /// What the program calls it.
        fn __name(&self) -> &'static str;
        /// The exception for it, where Python has one, with the errors before it or without.
        #[cfg(feature = "python")]
        fn __raised(&self, py: pyo3::Python<'_>, history: bool) -> Option<pyo3::PyErr>;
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
    (@has shown) => {
        /// What `repr` gives for the error that this is.
        #[doc(hidden)]
        pub fn __repr(&self) -> String {
            self.__whole().map_or_else(|| self.to_string(), |one| one.__repr())
        }
    };
    (@has named) => {
        /// What `repr` gives for the error that this is.
        #[doc(hidden)]
        pub fn __repr(&self) -> String {
            self.__whole().map_or_else(|| self.__named(), |one| one.__repr())
        }
    };
    (@has $word:ident) => {};
}
