// Made by Carnelian from main.crn. Change that file, not this one.

pub fn add(a: i64, b: i64) -> i64 {
    (crn::int(a) + b).at(2)
}

pub fn area(width: i64, height: i64) -> i64 {
    (crn::int(_twice(width)) * (crn::int(height) - 1) + add((-crn::int(width)).at(7), 3)).at(7)
}

fn _twice(r#type: i64) -> i64 {
    (crn::int(r#type) * 2).at(11)
}

pub fn nothing(count: i64) {
    add(count, 1);
}

pub fn lowest() -> i64 {
    -9223372036854775808
}

mod crn {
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
                None => panic!("main.crn:{line}: the result does not fit into int"),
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
}
