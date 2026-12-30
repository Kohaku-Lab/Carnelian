// Made by Carnelian from main.crn. Change that file, not this one.

//! Rust passes each positional or named collection as one argument.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub base: i64,
}

impl Series {
    pub fn new(base: i64) -> Self {
        Self { base }
    }

    pub fn plus(&self, xs: &[i64]) -> i64 {
        (crn::int(self.base) + crn::sum(xs, 16)).at(16)
    }
}

pub fn total(base: i64, items: &[i64], scale: i64, options: &carnelian_std::Dict<String, i64>) -> i64 {
    ((crn::int(base) + crn::sum(items, 5) + options.get("extra").copied().unwrap_or(0)) * scale).at(5)
}

pub fn dynamic(options: &carnelian_std::Dict<String, i64>) -> i64 {
    total(1, &({
        let mut out: Vec<i64> = Vec::new();
        out.push(2);
        out
    }), 1, &crn::options([carnelian_std::Dict::from([("suffix".to_owned(), 3)]), options.clone()], &["base", "scale"], 9))
}

pub fn main() {
    let values = vec![4, 5];
    println!("{}", Series::new(1).plus(&({
        let mut out: Vec<i64> = Vec::new();
        out.extend(values.clone());
        out
    })));
    println!("{}", total(1, &({
        let mut out: Vec<i64> = Vec::new();
        out.extend(values);
        out
    }), 2, &({
        let mut out: carnelian_std::Dict<String, i64> = carnelian_std::Dict::new();
        out.insert("extra".to_owned(), 9);
        out
    })));
}

mod crn {
    /// Joins named arguments, stopping at a name already given by position or by name.
    pub fn options<T>(
        parts: impl IntoIterator<Item = carnelian_std::Dict<String, T>>,
        reserved: &[&str],
        line: u32,
    ) -> carnelian_std::Dict<String, T> {
        let mut out = carnelian_std::Dict::new();
        for part in parts {
            for (key, value) in part {
                if reserved.contains(&key.as_str()) || out.contains_key(&key) {
                    panic!("main.crn:{line}: `{key}` is given twice");
                }
                out.insert(key, value);
            }
        }
        out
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

    /// The sum of ints, or a stop that names the line when it does not fit.
    pub fn sum(all: &[i64], line: u32) -> i64 {
        let sum: i128 = all.iter().map(|one| i128::from(*one)).sum();
        match i64::try_from(sum) {
            Ok(sum) => sum,
            Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }
}
