// Made by Carnelian from main.crn. Change that file, not this one.

//! A constant has capital letters in Rust.

pub const LIMIT: i64 = 3;

pub static TAGS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| vec!["a".to_owned(), "b".to_owned()]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub number: i64,
}

impl Port {
    pub const DEFAULT_PORT: i64 = 8080;

    pub fn new(number: i64) -> Self {
        Self { number }
    }
}

impl Default for Port {
    fn default() -> Self {
        Self::new(LIMIT)
    }
}

pub fn capped(size: i64) -> i64 {
    if size < LIMIT { size } else { (crn::int(LIMIT) + (*TAGS).len() as i64).at(13) }
}

pub fn doubled() -> i64 {
    LIMIT * 2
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
