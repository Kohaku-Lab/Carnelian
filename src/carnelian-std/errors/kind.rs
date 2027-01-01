//! An error that is a kind of another one.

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
    (@does cause $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// The new cause for the error in this one's place.
        fn __replace_cause(&mut self, cause: Option<std::sync::Arc<dyn std::error::Error + Send + Sync>>) {
            self.__assign_cause(cause);
        }
    };
    (@does local_cause $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// The new cause for a thread-local error.
        fn __replace_cause(&mut self, cause: Option<std::rc::Rc<dyn std::error::Error>>) {
            self.__assign_cause(cause);
        }
    };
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

    (@does copies $exact:ident $slot:tt $written:literal [$kind:path]) => {
        /// A copy that has nothing in common with it.
        fn __apart(&self, copies: &mut $crate::Copies) -> Box<dyn $kind> {
            Box::new($crate::Apart::apart_in(self, copies))
        }
    };
    (@does kept $exact:ident $slot:tt $written:literal [$kind:path]) => {
        /// The same error, as nobody asks for a copy of one that cannot be copied.
        fn __apart(&self, _: &mut $crate::Copies) -> Box<dyn $kind> {
            self.__copied()
        }
    };
    (@does says $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// What `repr` gives, by its own method.
        fn __repr(&self) -> String {
            $exact::repr(self)
        }
    };
    (@does named $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// What `repr` gives, which is its name and what it holds.
        fn __repr(&self) -> String {
            $crate::error_kind! { @inside $slot self one { return one.__repr() } }
            self.__named()
        }
    };
    (@does shown $exact:ident $slot:tt $written:literal $kind:tt) => {
        /// What `repr` gives, which is the text of the error.
        fn __repr(&self) -> String {
            $crate::error_kind! { @inside $slot self one { return one.__repr() } }
            self.to_string()
        }
    };
    (@does python $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @named $slot $written }
        /// The exception for it, where Python has one.
        #[cfg(feature = "python")]
        #[allow(unused_variables)]
        fn __raised(&self, py: pyo3::Python<'_>, history: bool) -> Option<pyo3::PyErr> {
            $crate::error_kind! { @inside $slot self one { return one.__raised(py, history) } }
            None
        }
    };
    (@does exported $exact:ident $slot:tt $written:literal $kind:tt) => {
        $crate::error_kind! { @named $slot $written }
        /// The exception for it, where Python has one.
        #[cfg(feature = "python")]
        fn __raised(&self, py: pyo3::Python<'_>, history: bool) -> Option<pyo3::PyErr> {
            Some(python::raised(py, self, history))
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
