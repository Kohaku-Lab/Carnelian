// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub count: i64,
}

pub type ItemRef = crn::Ref<Item>;

impl Item {
    pub fn new(name: String, count: i64) -> Self {
        Self { name, count }
    }
}

impl ItemRef {
    pub fn new(name: String, count: i64) -> Self {
        Item::new(name, count).into()
    }

    pub fn add(&self, n: i64) {
        {
            let count = &mut self.borrow_mut().count;
            *count = (crn::int(*count) + n).at(6);
        }
    }

    pub fn label(&self) -> String {
        let self_ = self.borrow();
        let t3: String = format!("{}: {}", self_.name.as_str(), self_.count);
        drop(self_);
        t3
    }
}

pub fn restock(items: &mut Vec<ItemRef>, n: i64) {
    for i in 0_i64..(items.len() as i64) {
        if crn::item(&*items, i, 14).borrow().count < n {
            crn::item(&*items, i, 15).add(n);
        }
    }
}

pub fn count(words: &[String]) -> carnelian_std::Dict<String, i64> {
    let mut counts: carnelian_std::Dict<String, i64> = carnelian_std::Dict::new();
    for word in words.iter().map(String::as_str) {
        {
            let table = &mut counts;
            let entry = table.get_or_insert_ref(word, 0);
            *entry = (crn::int(*entry) + 1_i64).at(21);
        }
    }
    counts
}

pub fn first_above(xs: &[i64], limit: i64) -> i64 {
    let mut at: i64 = 0;
    while at < (xs.len() as i64) {
        if *crn::item(xs, at, 28) > limit {
            break;
        }
        at = (crn::int(at) + 1_i64).at(30);
    }
    at
}

pub fn report(items: &[ItemRef]) -> String {
    let lines: Vec<String> = (1_i64..).zip(items.iter()).map(|(i, item)| format!("{} {}", format!("{:>2}", i), item.label().as_str())).collect();
    lines.join("\n")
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
