// Made by Carnelian from main.crn. Change that file, not this one.

//! A constant runs on first use, unlike a field default.

pub const LIMIT: i64 = 3;

pub const TWICE: i64 = 6;

pub static NUMBER: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| once());

pub static TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| text());

pub static MORE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| (crn::int(*NUMBER) + TWICE).at(7));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub amount: i64,
}

impl Base {
    pub fn value() -> &'static i64 {
        static VALUE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| once());
        &VALUE
    }

    pub fn new(amount: i64) -> Self {
        Self { amount }
    }
}

impl Default for Base {
    fn default() -> Self {
        Self::new(*Base::value())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub amount: i64,
    pub description: String,
}

impl Child {
    pub fn value() -> &'static i64 {
        Base::value()
    }

    pub fn label() -> &'static String {
        static VALUE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| text());
        &VALUE
    }

    pub fn new(amount: i64, description: String) -> Self {
        Self { amount, description }
    }
}

impl Default for Child {
    fn default() -> Self {
        Self::new(*Base::value(), Child::label().clone())
    }
}

/// What every kind of `Base` can do.
pub trait AnyBase: std::fmt::Debug + AnyBaseCopy + 'static {
    fn amount(&self) -> i64;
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
    fn amount(&self) -> i64 {
        self.amount
    }
}

impl AnyBase for Child {
    fn amount(&self) -> i64 {
        self.amount
    }
}

pub fn once() -> i64 {
    println!("number");
    4
}

pub fn text() -> String {
    println!("text");
    "ready".to_owned()
}

pub fn main() {
    println!("first");
    println!("{} {} {} {}", *TEXT, *MORE, *TEXT, *NUMBER);
    let child = Child::new(*Base::value(), Child::label().clone());
    println!("{} {} {} {} {}", child.amount, child.description, *Base::value(), *Child::value(), Child::label());
}

mod crn {
    /// A number while it is being calculated, or why there is none.
    pub struct Int(Result<i64, &'static str>);

    /// Begins a calculation.
    pub fn int(number: i64) -> Int {
        Int(Ok(number))
    }

    /// Why a calculation gives nothing.
    const TOO_LARGE: &str = "the result does not fit into int";

    impl Int {
        /// The result, or a stop that names the line.
        pub fn at(self, line: u32) -> i64 {
            match self.0 {
                Ok(number) => number,
                Err(why) => panic!("main.crn:{line}: {why}"),
            }
        }
    }

    macro_rules! steps {
        ($($name:ident $step:ident $with:expr;)*) => {$(
            impl std::ops::$name<Int> for Int {
                type Output = Int;

                fn $step(self, other: Int) -> Int {
                    Int(self.0.and_then(|a| other.0.and_then(|b| $with(a, b))))
                }
            }

            impl std::ops::$name<i64> for Int {
                type Output = Int;

                fn $step(self, other: i64) -> Int {
                    Int(self.0.and_then(|a| $with(a, other)))
                }
            }
        )*};
    }

    steps! {
        Add add |a: i64, b| a.checked_add(b).ok_or(TOO_LARGE);
        Sub sub |a: i64, b| a.checked_sub(b).ok_or(TOO_LARGE);
        Mul mul |a: i64, b| a.checked_mul(b).ok_or("the result does not fit into int; use bigint(a) * b");
    }

    impl std::ops::Neg for Int {
        type Output = Int;

        fn neg(self) -> Int {
            Int(self.0.and_then(|number| number.checked_neg().ok_or(TOO_LARGE)))
        }
    }
}
