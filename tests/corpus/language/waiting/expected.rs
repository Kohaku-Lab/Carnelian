// Made by Carnelian from main.crn. Change that file, not this one.

#[allow(async_fn_in_trait)]
pub trait Count: Clone + std::fmt::Debug + 'static {
    async fn get(&self) -> i64;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counter {
    pub count: i64,
}

impl Counter {
    pub fn new(count: i64) -> Self {
        Self { count }
    }

    pub async fn add(&mut self, n: i64) {
        self.count = (crn::int(self.count) + twice(n).await).at(9);
    }
}

impl Default for Counter {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Count for Counter {
    async fn get(&self) -> i64 {
        self.count
    }
}

pub async fn twice(n: i64) -> i64 {
    (crn::int(n) * 2).at(18)
}

pub async fn read<T: Clone + Count>(it: &T) -> i64 {
    it.get().await
}

pub async fn total(rows: &mut Vec<i64>) -> i64 {
    let mut c = Counter::new(0);
    for &n in &vec![2, 3] {
        rows.push(n);
        let _ = c.add(n).await;
        rows.push(read(&c).await);
    }
    (crn::int(twice(c.get().await).await) + 1).at(31)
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
