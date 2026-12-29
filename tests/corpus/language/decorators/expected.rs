// Made by Carnelian from main.crn. Change that file, not this one.

//! A public function retains its signature and wraps its original body once.

type Callback1 = std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>;

pub fn twice(f: Callback1) -> Callback1 {
    let f = f.clone();
    std::sync::Arc::new(move |x: i64| -> i64 {
        f(f(x))
    }) as std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>
}

/// Advance a number.
pub fn advance(x: i64) -> i64 {
    fn original(x: i64) -> i64 {
        (crn::int(x) + 1).at(11)
    }

    static WRAPPED: std::sync::LazyLock<std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>> =
        std::sync::LazyLock::new(|| self::twice(std::sync::Arc::new(original)));
    WRAPPED(x)
}

pub fn main() {
    println!("{} {} {}", advance(5), advance(7), advance(10));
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
