// Made by Carnelian from main.crn. Change that file, not this one.

//! Comprehensions counted with len() still evaluate elements that may stop.

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Boxed {
    pub value: i64,
}

pub type BoxedRef = crn::Ref<Boxed>;

impl Boxed {
    pub fn new(value: i64) -> Self {
        Self { value }
    }
}

impl BoxedRef {
    pub fn new(value: i64) -> Self {
        Boxed::new(value).into()
    }
    pub const TAG: i64 = 7;


    pub fn make() -> i64 {
        9
    }
}

pub fn count_div(xs: &[i64]) -> i64 {
    let t2: Vec<i64> = xs.iter().copied().map(|i| (crn::int(10_i64) / i).at(14)).collect();
    t2.len() as i64
}

pub fn count_index(words: &[String], n: i64) -> i64 {
    let mut t3: Vec<String> = Vec::new();
    for i in 0_i64..n {
        t3.push(crn::item(words, i, 18).to_owned());
    }
    t3.len() as i64
}

pub fn count_key(prices: &carnelian_std::Dict<String, i64>, keys: &[String]) -> i64 {
    let t3: Vec<i64> = keys.iter().map(String::as_str).map(|k| *crn::entry(prices, k, 22)).collect();
    t3.len() as i64
}

pub fn count_overflow(xs: &[i64]) -> i64 {
    let t2: Vec<i64> = xs.iter().copied().map(|x| (crn::int(x) + 1_i64).at(26)).collect();
    t2.len() as i64
}

pub fn count_quiet(xs: &[i64]) -> i64 {
    let t2: Vec<i64> = xs.iter().copied().filter(|&x| x > 0).collect();
    t2.len() as i64
}

pub fn read_const(items: &[Boxed], at: i64) -> i64 {
    let _owner = crn::item(items, at, 34);
    BoxedRef::TAG
}

pub fn call_static(items: &[Boxed], at: i64) -> i64 {
    let _owner = crn::item(items, at, 38);
    BoxedRef::make()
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

    impl<T> From<Ref<T>> for Shared<T> {
        /// The shared pointer without the handle.
        fn from(object: Ref<T>) -> Self { object.0 }
    }

    impl<T> carnelian_std::own::At<T> for Ref<T> {
        /// The data to read.
        fn borrow(&self) -> carnelian_std::own::Looking<'_, T> {
            carnelian_std::own::At::borrow(&self.0)
        }

        /// The data to change.
        fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> {
            carnelian_std::own::At::borrow_mut(&self.0)
        }

        /// The position of this object.
        fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {
            carnelian_std::own::At::trail(&self.0)
        }
    }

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
