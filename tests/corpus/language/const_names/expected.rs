// Made by Carnelian from main.crn. Change that file, not this one.

//! A constant has capital letters in Rust.

pub const LIMIT: i64 = 3;

std::thread_local! {
    pub static TAGS: std::mem::ManuallyDrop<crn::Shared<Vec<String>>> = {
        {
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }
        }
        std::mem::ManuallyDrop::new(crn::shared(vec!["a".to_owned(), "b".to_owned()]))
    };
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Port {
    pub number: i64,
}

pub type PortRef = crn::Ref<Port>;

impl Port {
    pub fn new(number: i64) -> Self {
        Self { number }
    }
}

impl PortRef {
    pub fn new(number: i64) -> Self {
        Port::new(number).into()
    }
    pub const DEFAULT_PORT: i64 = 8080;

}

impl Default for Port {
    fn default() -> Self {
        Self::new(port_default_number())
    }
}

pub fn capped(size: i64) -> i64 {
    if size < LIMIT { size } else {
        let t4: i64 = LIMIT;
        let t5: crn::Shared<Vec<String>> = TAGS.with(|one| (**one).clone());
        let t6: i64 = t5.borrow().len() as i64;
        (crn::int(t4) + t6).at(13)
    }
}

pub fn doubled() -> i64 {
    LIMIT * 2
}

pub fn port_default_number() -> i64 {
    LIMIT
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
