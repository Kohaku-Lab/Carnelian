// Made by Carnelian from main.crn. Change that file, not this one.

//! A constant runs on first use, unlike a field default.

pub const LIMIT: i64 = 3;

pub const TWICE: i64 = 6;

pub static NUMBER: std::sync::LazyLock<i64> = std::sync::LazyLock::new(once);

pub static TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(text);

pub static MORE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| (crn::int(*NUMBER) + TWICE).at(7));

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Base {
    pub amount: i64,
}

pub type BaseRef = crn::Ref<Base>;

impl Base {
    pub fn new(amount: i64) -> Self {
        Self { amount }
    }
}

impl BaseRef {
    pub fn new(amount: i64) -> Self {
        Base::new(amount).into()
    }
    #[allow(non_snake_case)]
    pub fn VALUE() -> &'static i64 {
        static VALUE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(once);
        &VALUE
    }

}

impl Default for Base {
    fn default() -> Self {
        Self::new(base_default_amount())
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Child {
    pub(crate) base: Base,
    pub label: String,
}

pub type ChildRef = crn::Ref<Child>;

impl Child {
    pub fn new(amount: i64, label: String) -> Self {
        Self { base: Base { amount }, label }
    }
}

impl ChildRef {
    pub fn new(amount: i64, label: String) -> Self {
        Child::new(amount, label).into()
    }
    #[allow(non_snake_case)]
    pub fn VALUE() -> &'static i64 {
        BaseRef::VALUE()
    }

    #[allow(non_snake_case)]
    pub fn LABEL() -> &'static String {
        static VALUE: std::sync::LazyLock<String> = std::sync::LazyLock::new(text);
        &VALUE
    }

}

impl Default for Child {
    fn default() -> Self {
        Self::new(base_default_amount(), child_default_label())
    }
}

pub fn once() -> i64 {
    println!("number");
    4
}

pub fn text() -> String {
    println!("text");
    "ready".to_owned()
}

pub fn main() {
    println!("first");
    println!("{} {} {} {}", TEXT.as_str(), *MORE, TEXT.as_str(), *NUMBER);
    let child: Child = Child::new(base_default_amount(), child_default_label());
    println!("{} {} {} {} {}", child.base.amount, child.label.as_str(), *BaseRef::VALUE(), *ChildRef::VALUE(), ChildRef::LABEL().as_str());
}

pub fn base_default_amount() -> i64 {
    *BaseRef::VALUE()
}

pub fn child_default_label() -> String {
    ChildRef::LABEL().clone()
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
}
