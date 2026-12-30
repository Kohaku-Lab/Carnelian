// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub count: i64,
}

impl Item {
    pub fn new(name: String, count: i64) -> Self {
        Self { name, count }
    }

    pub fn add(&mut self, n: i64) {
        self.count = (crn::int(self.count) + n).at(6);
    }

    pub fn label(&self) -> String {
        format!("{}: {}", self.name, self.count)
    }
}

pub fn restock(items: &mut Vec<Item>, n: i64) {
    for item in items.iter_mut() {
        if item.count < n {
            item.add(n);
        }
    }
}

pub fn count(words: &[String]) -> carnelian_std::Dict<String, i64> {
    let mut counts: carnelian_std::Dict<String, i64> = carnelian_std::Dict::new();
    for word in words {
        crn::renew(&mut counts, word.as_str(), |old| (crn::int(old.copied().unwrap_or(0)) + 1).at(21));
    }
    counts
}

pub fn first_above(xs: &[i64], limit: i64) -> i64 {
    let mut at = 0;
    while at < xs.len() as i64 {
        if *crn::item(xs, at, 28) > limit {
            break;
        }
        at = (crn::int(at) + 1).at(30);
    }
    at
}

pub fn report(items: &[Item]) -> String {
    let mut lines = Vec::new();
    for (i, item) in (1_i64..).zip(items.iter()) {
        lines.push(format!("{i:>2} {}", item.label()));
    }
    lines.join("\n")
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }

    /// Gives a key the value that `make` makes of the one that is there, if there is one.
    pub fn renew<K, V, Q>(
        all: &mut carnelian_std::Dict<K, V>,
        key: &Q,
        make: impl FnOnce(Option<&V>) -> V,
    ) where
        K: std::hash::Hash + Eq,
        Q: ?Sized + std::hash::Hash + carnelian_std::Equivalent<K> + ToOwned<Owned = K>,
    {
        match all.get_mut(key) {
            Some(value) => *value = make(Some(value)),
            None => {
                all.insert(key.to_owned(), make(None));
            }
        }
    }
}
