// Made by Carnelian from main.crn. Change that file, not this one.

//! What Rust sees of open types, functions as values, traits, and classes that are a kind of another.

/// Says which numbers pass.
pub trait Rule: std::fmt::Debug + RuleCopy + 'static {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
    }
    fn allows(&self, value: i64) -> bool;

    /// The numbers that pass.
    fn passing(&self, values: &[i64]) -> Vec<i64> {
        let mut out = Vec::new();
        for &value in values {
            if self.allows(value) {
                out.push(value);
            }
        }
        out
    }
}

/// Lets a `Box` of any `Rule` be copied.
pub trait RuleCopy {
    fn boxed_rule(&self) -> Box<dyn Rule>;
}

impl<T: Rule + Clone> RuleCopy for T {
    fn boxed_rule(&self) -> Box<dyn Rule> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Rule> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_rule()
    }
}

/// Lets small numbers pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub most: i64,
}

impl Limit {
    pub fn new(most: i64) -> Self {
        Self { most }
    }

    pub fn bound(&self) -> i64 {
        self.most
    }
}

impl Rule for Limit {
    fn allows(&self, value: i64) -> bool {
        value <= self.bound()
    }
}

/// Lets a few more pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loose {
    pub most: i64,
    pub extra: i64,
}

impl Loose {
    pub fn new(most: i64, extra: i64) -> Self {
        Self { most, extra }
    }

    pub fn bound(&self) -> i64 {
        (crn::int(self._limit_bound()) + self.extra).at(32)
    }

    fn _limit_bound(&self) -> i64 {
        self.most
    }
}

impl Rule for Loose {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
            || ty == std::any::TypeId::of::<Limit>()
    }
    fn allows(&self, value: i64) -> bool {
        value <= self.bound()
    }
}

/// Things on top of each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack<T> {
    pub items: Vec<T>,
}

impl<T: Clone> Stack<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self { items }
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn top(&self) -> Option<T> {
        if !self.items.is_empty() {
            return Some(crn::item(&self.items, -1, 45).clone());
        }
        None
    }
}

/// Counts words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counter {
    pub name: String,
    pub counts: carnelian_std::Dict<String, i64>,
}

impl Counter {
    pub fn new(name: &str) -> Self {
        Self { name: crn::strip(name).to_owned(), counts: carnelian_std::Dict::<String, i64>::new() }
    }

    pub fn add(&mut self, word: &str) {
        crn::renew(&mut self.counts, word, |old| (crn::int(old.copied().unwrap_or(0)) + 1).at(60));
    }

    pub fn len(&self) -> i64 {
        self.counts.len() as i64
    }

    pub fn text(&self) -> String {
        format!("{}: {}", self.name, self.len())
    }
}

impl std::fmt::Display for Counter {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.text())
    }
}

/// What every kind of `Limit` can do.
pub trait AnyLimit: Rule + std::fmt::Debug + AnyLimitCopy + 'static {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
    }
    fn most(&self) -> i64;
    fn bound(&self) -> i64;
}

/// Lets a `Box` of any `AnyLimit` be copied.
pub trait AnyLimitCopy {
    fn boxed_any_limit(&self) -> Box<dyn AnyLimit>;
}

impl<T: AnyLimit + Clone> AnyLimitCopy for T {
    fn boxed_any_limit(&self) -> Box<dyn AnyLimit> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn AnyLimit> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_any_limit()
    }
}

impl AnyLimit for Limit {
    fn most(&self) -> i64 {
        self.most
    }
    fn bound(&self) -> i64 {
        Limit::bound(self)
    }
}

impl AnyLimit for Loose {
    #[doc(hidden)]
    fn __crn_is(&self, ty: std::any::TypeId) -> bool {
        ty == std::any::TypeId::of::<Self>()
            || ty == std::any::TypeId::of::<Limit>()
    }
    fn most(&self) -> i64 {
        self.most
    }
    fn bound(&self) -> i64 {
        Loose::bound(self)
    }
}

/// The largest item, if there is one.
pub fn largest<T: Clone + PartialOrd>(items: &[T]) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    let mut best = crn::item(items, 0, 73).clone();
    for item in items {
        if &best < item {
            best = item.clone();
        }
    }
    Some(best)
}

/// Every item, changed.
pub fn changed<T: Clone, U: Clone>(items: &[T], change: impl Fn(&T) -> U) -> Vec<U> {
    let mut out = Vec::new();
    for item in items {
        out.push(change(item));
    }
    out
}

/// How many rules let a number pass.
pub fn count(rules: &[Box<dyn Rule>], value: i64) -> i64 {
    ({
        let mut out = Vec::new();
        for rule in rules {
            if rule.allows(value) {
                out.push(rule.clone());
            }
        }
        out
    }).len() as i64
}

/// The bound of every kind of limit.
pub fn bounds(limits: &[Box<dyn AnyLimit>]) -> Vec<i64> {
    let mut out = Vec::new();
    for limit in limits {
        out.push(limit.bound());
    }
    out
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
        Mul mul |a: i64, b| a.checked_mul(b).ok_or(TOO_LARGE);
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

    /// A text without the space at both ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
    }
}
