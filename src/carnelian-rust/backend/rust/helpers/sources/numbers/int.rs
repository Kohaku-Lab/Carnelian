//! Arithmetic that notices when a number does not fit.

/// A number while it is being calculated, or nothing once a step did not fit.
pub struct Int(Option<i64>);

/// Begins a calculation.
pub fn int(number: i64) -> Int {
    Int(Some(number))
}

impl Int {
    /// The result, or a stop that names the line.
    pub fn at(self, line: u32) -> i64 {
        match self.0 {
            Some(number) => number,
            None => panic!("{FILE}:{line}: the result does not fit into int"),
        }
    }
}

macro_rules! steps {
    ($($name:ident $step:ident $checked:ident;)*) => {$(
        impl std::ops::$name<Int> for Int {
            type Output = Int;

            fn $step(self, other: Int) -> Int {
                Int(self.0.zip(other.0).and_then(|(a, b)| a.$checked(b)))
            }
        }

        impl std::ops::$name<i64> for Int {
            type Output = Int;

            fn $step(self, other: i64) -> Int {
                Int(self.0.and_then(|a| a.$checked(other)))
            }
        }
    )*};
}

steps! {
    Add add checked_add;
    Sub sub checked_sub;
    Mul mul checked_mul;
}

impl std::ops::Neg for Int {
    type Output = Int;

    fn neg(self) -> Int {
        Int(self.0.and_then(i64::checked_neg))
    }
}
