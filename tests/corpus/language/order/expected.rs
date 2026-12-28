// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub first: i64,
    pub second: String,
}

impl Pair {
    pub fn new(first: i64, second: String) -> Self {
        Self { first, second }
    }
}

pub fn one(number: i64) -> i64 {
    (crn::int(number) + 1).at(7)
}

pub fn text() -> String {
    "t".to_owned()
}

pub fn written_order(numbers: &[i64]) -> Pair {
    let second_ = text();
    let first_ = one(*crn::item(numbers, 0, 16));
    Pair::new(first_, second_)
}

pub fn nothing_to_wait_for(n: i64) -> Pair {
    Pair::new(one(n), "s".to_owned())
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }
}
