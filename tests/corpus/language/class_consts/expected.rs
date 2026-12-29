// Made by Carnelian from main.crn. Change that file, not this one.

//! Class-body constant scope rules that intentionally go beyond Python's quirks.

pub const A: i64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
}

impl Base {
    pub const A: i64 = 2;

    pub const B: i64 = 6;

    pub fn tags() -> &'static Vec<String> {
        static VALUE: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| vec!["a".to_owned(), "b".to_owned()]);
        &VALUE
    }

    pub fn new() -> Self {
        Self {}
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub n: i64,
}

impl Child {
    pub const A: i64 = Base::A;

    pub const B: i64 = Base::B;

    pub fn tags() -> &'static Vec<String> {
        Base::tags()
    }

    pub const DOUBLE: i64 = 4;

    pub fn new(n: i64) -> Self {
        Self { n }
    }

    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, Child::A)
    }
}

impl Default for Child {
    fn default() -> Self {
        Self::new(Child::A)
    }
}

/// What every kind of `Base` can do.
pub trait AnyBase: std::fmt::Debug + AnyBaseCopy + 'static {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
    }
}

/// Lets a `Box` of any `AnyBase` be copied.
pub trait AnyBaseCopy {
    fn boxed_any_base(&self) -> Box<dyn AnyBase>;
}

impl<T: AnyBase + Clone> AnyBaseCopy for T {
    fn boxed_any_base(&self) -> Box<dyn AnyBase> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn AnyBase> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_any_base()
    }
}

impl AnyBase for Base {
}

impl AnyBase for Child {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
            || ty == std::any::TypeId::of::<Base>()
    }
}

#[cfg(test)]
#[test]
pub fn test_class_body_const_scope() {
    assert!(Base::B == 6, "main.crn:21: this does not hold");
    assert!(Child::A == 2, "main.crn:22: this does not hold");
    assert!(Child::DOUBLE == 4, "main.crn:23: this does not hold");
    assert!(Child::tags() == &vec!["a".to_owned(), "b".to_owned()], "main.crn:24: this does not hold");
    let child = Child::new(Child::A);
    assert!(child.n == 2, "main.crn:26: this does not hold");
    assert!(child.more(Child::A) == (2, 1, 2), "main.crn:27: this does not hold");
}
