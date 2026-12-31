// Made by Carnelian from main.crn. Change that file, not this one.

#[allow(async_fn_in_trait)]
pub trait Count: Clone + std::fmt::Debug + 'static {
    async fn get(&self) -> i64;
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Counter {
    pub count: i64,
}

pub type CounterRef = crn::Ref<Counter>;

impl Counter {
    pub fn new(count: i64) -> Self {
        Self { count }
    }
}

impl CounterRef {
    pub fn new(count: i64) -> Self {
        Counter::new(count).into()
    }

    pub async fn add(&self, n: i64) {
        let old: i64 = self.borrow().count;
        self.borrow_mut().count = (crn::int(old) + twice(n).await).at(9);
    }
}

impl Default for Counter {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Count for CounterRef {
    async fn get(&self) -> i64 {
        self.borrow().count
    }
}

pub async fn twice(n: i64) -> i64 {
    (crn::int(n) * 2_i64).at(18)
}

pub async fn read<T: Clone + Count>(it: &T) -> i64 {
    it.get().await
}

pub async fn total(rows: &mut Vec<i64>) -> i64 {
    let c: CounterRef = CounterRef::new(0_i64);
    for n in vec![2, 3].iter().copied() {
        rows.push(n);
        c.add(n).await;
        rows.push(read(&c).await);
    }
    (crn::int(twice(c.get().await).await) + 1_i64).at(31)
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
