// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Int(i64),
    Str(String),
}

impl From<i64> for Id {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<String> for Id {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}
pub use self::Id as IntOrStr;

#[derive(Clone, Debug, PartialEq)]
pub enum OrderOrUser {
    Order(OrderRef),
    User(UserRef),
}

impl From<OrderRef> for OrderOrUser {
    fn from(value: OrderRef) -> Self {
        Self::Order(value)
    }
}

impl From<UserRef> for OrderOrUser {
    fn from(value: UserRef) -> Self {
        Self::User(value)
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct User {
    pub key: IntOrStr,
}

pub type UserRef = crn::Ref<User>;

impl User {
    pub fn new(key: IntOrStr) -> Self {
        Self { key }
    }
}

impl UserRef {
    pub fn new(key: IntOrStr) -> Self {
        User::new(key).into()
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Order {
    pub number: i64,
}

pub type OrderRef = crn::Ref<Order>;

impl Order {
    pub fn new(number: i64) -> Self {
        Self { number }
    }
}

impl OrderRef {
    pub fn new(number: i64) -> Self {
        Order::new(number).into()
    }
}

pub fn key(item: &OrderOrUser) -> IntOrStr {
    'way2: {
        let t2 = match item {
            OrderOrUser::User(part2) => part2,
            _ => {
                break 'way2;
            }
        };
        let t2 = t2.borrow();
        let value = &t2.key;
        return value.clone();
    }
    'way3: {
        if !matches!(item, OrderOrUser::Order(_)) {
            break 'way3;
        }
        return IntOrStr::Int((match &item { OrderOrUser::Order(part) => part, _ => unreachable!() }).borrow().number);
    }
    unreachable!();
}

pub fn same(item: &OrderOrUser) -> bool {
    'way2: {
        if !matches!(item, OrderOrUser::User(_)) {
            break 'way2;
        }
        return (match &item { OrderOrUser::User(part) => part, _ => unreachable!() }).borrow().key == IntOrStr::Str("tea".to_owned());
    }
    'way3: {
        let t7 = match item {
            OrderOrUser::Order(part7) => part7,
            _ => {
                break 'way3;
            }
        };
        let number: i64 = t7.borrow().number;
        return number == 5;
    }
    unreachable!();
}

pub fn next_id(x: &IntOrStr) -> IntOrStr {
    if matches!(x, IntOrStr::Int(..)) {
        return IntOrStr::Int((crn::int(*(match &x { IntOrStr::Int(part) => part, _ => unreachable!() })) + 1_i64).at(30));
    }
    IntOrStr::Str((match &x { IntOrStr::Str(part) => part, _ => unreachable!() }).to_uppercase())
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
