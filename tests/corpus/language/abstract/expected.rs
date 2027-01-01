// Made by Carnelian from main.crn. Change that file, not this one.

//! What Rust sees of open types, functions as values, traits, and classes that are a kind of another.

#[allow(unused_imports)]
use carnelian_std::own::At as _;

/// Says which numbers pass.
pub trait Rule: std::fmt::Debug + RuleApart + 'static {
    fn allows(&self, value: i64) -> bool;

    /// The numbers that pass.
    fn passing(&self, values: &[i64]) -> Vec<i64> {
        values.iter().copied().filter(|&value| self.allows(value)).collect()
    }
}

/// An independent copy of any `Rule`.
pub trait RuleApart {
    /// The copy, as a part of a larger one.
    fn apart_rule(&self, copies: &mut carnelian_std::Copies) -> std::rc::Rc<dyn Rule>;
}

impl<T: Rule + carnelian_std::Apart> RuleApart for T {
    fn apart_rule(&self, copies: &mut carnelian_std::Copies) -> std::rc::Rc<dyn Rule> {
        std::rc::Rc::new(carnelian_std::Apart::apart_in(self, copies))
    }
}

impl carnelian_std::ApartRc for dyn Rule {
    /// A separate object of the same kind, which is the same one wherever this one is.
    fn apart_rc(
        this: &std::rc::Rc<Self>,
        copies: &mut carnelian_std::Copies,
    ) -> std::rc::Rc<Self> {
        copies.once(&**this, |copies| this.apart_rule(copies))
    }
}

/// Lets small numbers pass.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Limit {
    pub most: i64,
}

pub type LimitSelf = crn::Ref<Limit>;

impl Limit {
    pub fn new(most: i64) -> Self {
        Self { most }
    }
}

impl LimitRef {
    pub fn new(most: i64) -> Self {
        Limit::new(most).into()
    }
}

impl LimitSelf {
    pub fn bound(&self) -> i64 {
        self.borrow().most
    }
}

impl crn::Repr for Limit {
    fn write(&self, out: &mut String) {
        *out += "Limit(";
        *out += "most=";
        crn::Repr::write(&self.most, out);
        *out += ")";
    }
}

impl carnelian_std::Apart for Limit {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            most: carnelian_std::Apart::apart_in(&self.most, copies),
        }
    }
}

impl Rule for LimitSelf {
    fn allows(&self, value: i64) -> bool {
        value <= self.bound()
    }
}

carnelian_std::family! {
    pub LimitRef = AnyLimitKind of Limit, LimitSelf: equal {
        pub fn bound(&self) -> i64;
    }
    for Rule {
        fn allows(&self, value: i64) -> bool;
    }
}

carnelian_std::kind! { LimitSelf of Limit, LimitRef: shown, equal, copied; }

/// Lets a few more pass.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Loose {
    pub limit: Limit,
    pub extra: i64,
}

pub type LooseRef = crn::Ref<Loose>;

impl Loose {
    pub fn new(most: i64, extra: i64) -> Self {
        Self { limit: Limit { most }, extra }
    }
}

impl LooseRef {
    pub fn new(most: i64, extra: i64) -> Self {
        Loose::new(most, extra).into()
    }

    pub fn bound(&self) -> i64 {
        (crn::int(self._limit_bound()) + self.borrow().extra).at(32)
    }

    fn _limit_bound(&self) -> i64 {
        self.borrow().limit.most
    }
}

impl crn::Repr for Loose {
    fn write(&self, out: &mut String) {
        *out += "Loose(";
        *out += "most=";
        crn::Repr::write(&self.limit.most, out);
        *out += ", extra=";
        crn::Repr::write(&self.extra, out);
        *out += ")";
    }
}

impl carnelian_std::Apart for Loose {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            limit: carnelian_std::Apart::apart_in(&self.limit, copies),
            extra: carnelian_std::Apart::apart_in(&self.extra, copies),
        }
    }
}

impl Rule for LooseRef {
    #[allow(dead_code)]
    fn allows(&self, value: i64) -> bool {
        value <= self.bound()
    }
}

carnelian_std::kind! {
    LooseRef of Loose: shown, equal, copied;
    in LimitRef = AnyLimitKind as Limit, by limit {
        fn bound(&self) -> i64;
    }
    for Rule {
        fn allows(&self, value: i64) -> bool;
    }
}

/// Things on top of each other.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Stack<T> {
    pub items: Vec<T>,
}

pub type StackRef<T> = crn::OwnRef<Stack<T>>;

impl<T: Clone> Stack<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self { items }
    }
}

impl<T: Clone> StackRef<T> {
    pub fn new(items: Vec<T>) -> Self {
        Stack::new(items).into()
    }

    pub fn push(&self, item: &T) {
        let field = carnelian_std::own::Field::new(self.clone(), "items", |one| &one.items, |one| &mut one.items);
        field.borrow_mut().push(item.clone());
        drop(field);
    }

    pub fn top(&self) -> Option<T> where T: carnelian_std::Apart {
        if !self.borrow().items.is_empty() {
            return Some(carnelian_std::Apart::apart(crn::item(&self.borrow().items, -1, 45)));
        }
        None
    }
}

impl<T: Clone + carnelian_std::Apart> carnelian_std::Apart for Stack<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            items: carnelian_std::Apart::apart_in(&self.items, copies),
        }
    }
}

/// Counts words.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Counter {
    pub name: String,
    pub counts: crn::Shared<carnelian_std::Dict<String, i64>>,
}

pub type CounterRef = crn::Ref<Counter>;

impl Counter {
    pub fn new(name: &str) -> Self {
        let name_: &str = crn::strip(name);
        let counts: carnelian_std::Dict<String, i64> = carnelian_std::Dict::new();
        Counter { name: name_.to_owned(), counts: crn::shared(counts) }
    }
}

impl CounterRef {
    pub fn new(name: &str) -> Self {
        Counter::new(name).into()
    }

    pub fn add(&self, word: &str) {
        let self_ = self.borrow();
        let count: i64 = self_.counts.borrow().get(word).cloned().unwrap_or(0_i64);
        let value: i64 = (crn::int(count) + 1_i64).at(60);
        self_.counts.borrow_mut().insert(word.to_owned(), value);
    }

    pub fn len(&self) -> i64 {
        self.borrow().counts.borrow().len() as i64
    }

    pub fn text(&self) -> String {
        format!("{}: {}", self.borrow().name, crn::valid_length(self.len(), 66))
    }
}

impl carnelian_std::Apart for Counter {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            name: carnelian_std::Apart::apart_in(&self.name, copies),
            counts: carnelian_std::Apart::apart_in(&self.counts, copies),
        }
    }
}

impl std::fmt::Display for CounterRef {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.text())
    }
}

/// The largest item, if there is one.
pub fn largest<T: Clone + PartialOrd>(items: &[T]) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    let mut best = crn::item(items, 0, 73);
    for item in items.iter() {
        if best < item {
            best = item;
        }
    }
    Some(best.clone())
}

/// Every item, changed.
pub fn changed<T: Clone, U: Clone>(items: &[T], change: &std::rc::Rc<dyn Fn(&T) -> U>) -> Vec<U> {
    items.iter().map(|item| change(item)).collect()
}

/// How many rules let a number pass.
pub fn count(rules: &[std::rc::Rc<dyn Rule>], value: i64) -> i64 {
    let rules: Vec<std::rc::Rc<dyn Rule>> = rules.iter().filter(|&rule| rule.allows(value)).map(|rule| rule.clone()).collect();
    rules.len() as i64
}

/// The bound of every kind of limit.
pub fn bounds(limits: &[LimitRef]) -> Vec<i64> {
    limits.iter().map(|limit| limit.bound()).collect()
}

#[allow(dead_code)]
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

    pub use carnelian_std::own::plain as own;

    /// The cell of an object.
    pub type Slot<T> = std::cell::RefCell<T>;

    /// A pointer to an object.
    pub type Counted<K> = std::rc::Rc<K>;

    carnelian_std::handles!(Ref of Slot);

    impl<K: ?Sized + kin::Member, T: 'static> Repr for Kin<K, T> {
        fn write(&self, out: &mut String) { kin::Handled::member(self).write(out); }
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

    impl<T: carnelian_std::Apart> carnelian_std::Apart for Ref<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for Ref<T> {
        type Inside = T;

        /// A handle to a new object.
        fn begun(data: T) -> Self { Self::from(data) }

        /// The number of handles.
        fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

        /// Look at the data.
        fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
            carnelian_std::Pointer::look(&self.0, with)
        }

        /// Change the data.
        fn change(&self, with: impl FnOnce(&mut T)) {
            carnelian_std::Pointer::change(&self.0, with)
        }
    }

    use carnelian_std::own::At as _;

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct OwnRef<T>(pub(super) own::Shared<T>);

    impl<T> Clone for OwnRef<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for OwnRef<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            own::place(&self.0) == own::place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for OwnRef<T> {
        type Target = own::Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for OwnRef<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(own::shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for OwnRef<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

    impl<T> carnelian_std::own::At<T> for OwnRef<T> {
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

    impl<T: carnelian_std::Apart> carnelian_std::Apart for OwnRef<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for OwnRef<T> {
        type Inside = T;

        /// A handle to a new object.
        fn begun(data: T) -> Self { Self::from(data) }

        /// The number of handles.
        fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

        /// Look at the data.
        fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
            carnelian_std::Pointer::look(&self.0, with)
        }

        /// Change the data.
        fn change(&self, with: impl FnOnce(&mut T)) {
            carnelian_std::Pointer::change(&self.0, with)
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

    /// Zero is a valid length, but a negative one cannot describe a collection.
    pub fn valid_length<T: Ord + From<i32>>(n: T, line: u32) -> T {
        if n < T::from(0) {
            panic!("main.crn:{line}: __len__() returned a negative length");
        }
        n
    }

    /// A value as it is written in a program.
    pub fn repr<T: Repr + ?Sized>(value: &T) -> String {
        let mut out = String::new();
        value.write(&mut out);
        out
    }

    /// What can be written as in a program.
    pub trait Repr {
        /// Adds the value to a text.
        fn write(&self, out: &mut String);
    }

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
        }
    }

    /// A text without the space at both ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
    }
}
