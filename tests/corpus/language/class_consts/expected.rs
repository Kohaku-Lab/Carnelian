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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grandchild {
    pub n: i64,
}

impl Grandchild {
    pub const DOUBLE: i64 = Child::DOUBLE;

    pub const B: i64 = Child::B;

    pub fn tags() -> &'static Vec<String> {
        Child::tags()
    }

    pub const A: i64 = 5;

    pub fn new(n: i64) -> Self {
        Self { n }
    }

    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, Grandchild::A)
    }
}

impl Default for Grandchild {
    fn default() -> Self {
        Self::new(Child::A)
    }
}

/// What every kind of `Base` can do.
pub trait AnyBase: std::fmt::Debug + AnyBaseCopy + 'static {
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
}

impl AnyBase for Grandchild {
}

/// What every kind of `Child` can do.
pub trait AnyChild: std::fmt::Debug + AnyChildCopy + 'static {
    fn n(&self) -> i64;
    fn more(&self, x: i64) -> (i64, i64, i64);
}

/// Lets a `Box` of any `AnyChild` be copied.
pub trait AnyChildCopy {
    fn boxed_any_child(&self) -> Box<dyn AnyChild>;
}

impl<T: AnyChild + Clone> AnyChildCopy for T {
    fn boxed_any_child(&self) -> Box<dyn AnyChild> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn AnyChild> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_any_child()
    }
}

impl AnyChild for Child {
    fn n(&self) -> i64 {
        self.n
    }
    fn more(&self, x: i64) -> (i64, i64, i64) {
        Child::more(self, x)
    }
}

impl AnyChild for Grandchild {
    fn n(&self) -> i64 {
        self.n
    }
    fn more(&self, x: i64) -> (i64, i64, i64) {
        Grandchild::more(self, x)
    }
}

#[cfg(test)]
#[test]
pub fn test_class_body_const_scope() {
    assert!(Base::B == 6, "main.crn:25: this does not hold");
    assert!(Child::A == 2, "main.crn:26: this does not hold");
    assert!(Child::DOUBLE == 4, "main.crn:27: this does not hold");
    assert!(Child::tags() == &vec!["a".to_owned(), "b".to_owned()], "main.crn:28: this does not hold");
    let child = Child::new(Child::A);
    assert!(child.n == 2, "main.crn:30: this does not hold");
    assert!(child.more(Child::A) == (2, 1, 2), "main.crn:31: this does not hold");
    assert!(Grandchild::new(Child::A).n == 2, "main.crn:32: this does not hold");
    assert!(Grandchild::new(Child::A).more(Child::A) == (2, 1, 5), "main.crn:33: this does not hold");
}
