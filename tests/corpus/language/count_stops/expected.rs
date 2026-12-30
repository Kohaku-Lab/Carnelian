// Made by Carnelian from main.crn. Change that file, not this one.

//! Comprehensions counted with len() still evaluate elements that may stop.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boxed {
    pub value: i64,
}

impl Boxed {
    pub const TAG: i64 = 7;

    pub fn new(value: i64) -> Self {
        Self { value }
    }

    pub fn make() -> i64 {
        9
    }
}

pub fn count_div(xs: &[i64]) -> i64 {
    let mut count = 0_i64;
    for &i in xs {
        let _ = (crn::int(10) / i).at(14);
        count = count + 1;
    }
    count
}

pub fn count_index(words: &[String], n: i64) -> i64 {
    let mut count = 0_i64;
    for i in 0..n {
        let _ = crn::item(words, i, 18);
        count = count + 1;
    }
    count
}

pub fn count_key(prices: &carnelian_std::Dict<String, i64>, keys: &[String]) -> i64 {
    let mut count = 0_i64;
    for k in keys {
        let _ = *crn::entry(prices, k.as_str(), 22);
        count = count + 1;
    }
    count
}

pub fn count_overflow(xs: &[i64]) -> i64 {
    let mut count = 0_i64;
    for &x in xs {
        let _ = (crn::int(x) + 1).at(26);
        count = count + 1;
    }
    count
}

pub fn count_quiet(xs: &[i64]) -> i64 {
    let mut count = 0_i64;
    for &x in xs {
        if x > 0 {
            count = count + 1;
        }
    }
    count
}

pub fn read_const(items: &[Boxed], at: i64) -> i64 {
    let _ = crn::item(items, at, 34);
    Boxed::TAG
}

pub fn call_static(items: &[Boxed], at: i64) -> i64 {
    let _ = crn::item(items, at, 38);
    Boxed::make()
}

mod crn {
    /// The value for a key, or a stop that names the line.
    pub fn entry<'a, K, V, Q>(all: &'a carnelian_std::Dict<K, V>, key: &Q, line: u32) -> &'a V
    where
        Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<K>,
    {
        match all.get(key) {
            Some(value) => value,
            None => panic!("main.crn:{line}: there is no key {key:?}"),
        }
    }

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

    /// `a / b`, rounded down.
    fn whole_part(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let whole = a.checked_div(b).ok_or(TOO_LARGE)?;
        Ok(if a % b != 0 && (a < 0) != (b < 0) { whole - 1 } else { whole })
    }

    /// What is left of `a` after that, which has the sign of `b`.
    fn rest(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let rest = a.wrapping_rem(b);
        Ok(if rest != 0 && (rest < 0) != (b < 0) { rest + b } else { rest })
    }

    steps! {
        Div div whole_part;
        Rem rem rest;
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
