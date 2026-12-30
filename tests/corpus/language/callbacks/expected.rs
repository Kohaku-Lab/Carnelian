// Made by Carnelian from main.crn. Change that file, not this one.

//! Callbacks whose lifetime exceeds the function that made them.

type Callback1 = std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>;

#[derive(Clone)]
pub struct Handler {
    pub run: std::sync::Arc<dyn Fn(&str) -> i64 + Send + Sync>,
}

impl Handler {
    pub fn new(run: std::sync::Arc<dyn Fn(&str) -> i64 + Send + Sync>) -> Self {
        Self { run }
    }

    pub fn apply(&self, value: &str) -> i64 {
        (self.run)(value)
    }
}

pub fn adder(n: i64) -> Callback1 {
    std::sync::Arc::new(move |x: i64| -> i64 {
        (crn::int(x) + n).at(12)
    }) as std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>
}

pub fn capture(text: &str) -> std::sync::Arc<dyn Fn(&str) -> String + Send + Sync> {
    let text = text.to_owned();
    std::sync::Arc::new(move |suffix: &str| -> String {
        format!("{text}{suffix}")
    }) as std::sync::Arc<dyn Fn(&str) -> String + Send + Sync>
}

pub fn twice(f: Callback1) -> Callback1 {
    let both = {
        let f = f.clone();
        std::sync::Arc::new(move |n: i64| -> i64 {
            f(f(n))
        }) as std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>
    };
    both
}

pub fn sizes() -> std::sync::Arc<dyn Fn() -> u64 + Send + Sync> {
    let n: u64 = 7;
    std::sync::Arc::new(move || -> u64 {
        n
    }) as std::sync::Arc<dyn Fn() -> u64 + Send + Sync>
}

pub fn fixed() -> std::sync::Arc<dyn Fn() -> i64 + Send + Sync> {
    let n = 7;
    let give = std::sync::Arc::new(move || -> i64 {
        n
    }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>;
    give
}

pub fn main() {
    let n = 7;
    let mut fs: Vec<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>> = Vec::new();
    for _ in 0..2_i64 {
        fs.push(std::sync::Arc::new(move || -> i64 {
            n
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
    }
    fs.push(std::sync::Arc::new(move || -> i64 {
        7
    }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
    println!("{} {} {} {} {}", (crn::item(&fs, 0, 46))(), (crn::item(&fs, 1, 46))(), (crn::item(&fs, 2, 46))(), (fixed())(), crn::count((sizes())(), 46));
    let handler = Handler::new(std::sync::Arc::new(move |word: &str| -> i64 {
        word.chars().count() as i64
    }) as std::sync::Arc<dyn Fn(&str) -> i64 + Send + Sync>);
    println!("{} {}", (handler.run)("example"), handler.apply("abc"));
    println!("{}", (twice(adder(3)))(1));
    println!("{}", (capture("begin"))("ning"));
}

mod crn {
    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }
}
