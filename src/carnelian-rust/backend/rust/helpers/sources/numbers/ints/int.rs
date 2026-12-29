//! Arithmetic that notices when a number does not fit.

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
            Err(why) => panic!("{FILE}:{line}: {why}"),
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
