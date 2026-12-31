// Made by Carnelian from main.crn. Change that file, not this one.

//! Rust passes each positional or named collection as one argument.

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Series {
    pub base: i64,
}

pub type SeriesRef = crn::Ref<Series>;

impl Series {
    pub fn new(base: i64) -> Self {
        Self { base }
    }
}

impl SeriesRef {
    pub fn new(base: i64) -> Self {
        Series::new(base).into()
    }

    pub fn plus(&self, xs: &crn::Shared<Vec<i64>>) -> i64 {
        let base: i64 = self.borrow().base;
        let total: i64 = crn::sum(&*xs.borrow(), 16);
        (crn::int(base) + total).at(16)
    }
}

pub fn total(base: i64, items: &crn::Shared<Vec<i64>>, scale: i64, options: &crn::Shared<carnelian_std::Dict<String, i64>>) -> i64 {
    let total: i64 = crn::sum(&*items.borrow(), 5);
    let value: i64 = (crn::int(base) + total).at(5);
    let option: i64 = options.borrow().get("extra").cloned().unwrap_or(0_i64);
    (crn::int((crn::int(value) + option).at(5)) * scale).at(5)
}

pub fn dynamic(options: &carnelian_std::Dict<String, i64>) -> i64 {
    total(1_i64, &crn::shared(vec![2]), 1_i64, &crn::shared(crn::options([crn::options([carnelian_std::Dict::from([("suffix".to_owned(), 3)]).clone()], &[], 9).clone(), options.clone()], &["base", "scale"], 9)))
}

pub fn main() {
    let values: Vec<i64> = vec![4, 5];
    let series: SeriesRef = SeriesRef::new(1_i64);
    let items: crn::Shared<Vec<i64>> = crn::shared(Vec::new());
    items.borrow_mut().extend_from_slice(&values);
    println!("{}", series.plus(&items));
    let items: crn::Shared<Vec<i64>> = crn::shared(Vec::new());
    items.borrow_mut().extend_from_slice(&values);
    let options: crn::Shared<carnelian_std::Dict<String, i64>> = crn::shared(carnelian_std::Dict::new());
    let other_items: carnelian_std::Dict<String, i64> = carnelian_std::Dict::from([("extra".to_owned(), 9)]);
    crn::dict_update(&mut *options.borrow_mut(), &other_items);
    println!("{}", total(1_i64, &items, 2_i64, &options));
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives the place of an object, which no other one has meanwhile.
    pub fn place<T>(one: &Shared<T>) -> *const () {
        std::rc::Rc::as_ptr(one).cast()
    }

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct Ref<T>(pub(super) Shared<T>);

    impl<T> Clone for Ref<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for Ref<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            place(&self.0) == place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for Ref<T> {
        type Target = Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for Ref<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for Ref<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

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

    /// Inserts every entry of `other` into `all`, overwriting keys that are already there.
    pub fn dict_update<K: std::hash::Hash + Eq + Clone, V: Clone>(
        all: &mut carnelian_std::Dict<K, V>,
        other: &carnelian_std::Dict<K, V>,
    ) {
        all.reserve(other.len());
        for (key, value) in other {
            all.insert(key.clone(), value.clone());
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

    /// The sum of ints, or a stop that names the line when it does not fit.
    pub fn sum(all: impl IntoIterator<Item = impl std::borrow::Borrow<i64>>, line: u32) -> i64 {
        let sum: i128 = all.into_iter().map(|one| i128::from(*one.borrow())).sum();
        match i64::try_from(sum) {
            Ok(sum) => sum,
            Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }
}
