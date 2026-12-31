// Made by Carnelian from main.crn. Change that file, not this one.

//! Callbacks whose lifetime exceeds the function that made them.

type Callback1 = std::rc::Rc<dyn Fn(i64) -> i64>;

#[derive(Clone)]
pub struct Handler {
    pub run: std::rc::Rc<dyn Fn(&str) -> i64>,
}

pub type HandlerRef = crn::Ref<Handler>;

impl Handler {
    pub fn new(run: std::rc::Rc<dyn Fn(&str) -> i64>) -> Self {
        Self { run }
    }
}

impl HandlerRef {
    pub fn new(run: std::rc::Rc<dyn Fn(&str) -> i64>) -> Self {
        Handler::new(run).into()
    }

    pub fn apply(&self, value: &str) -> i64 {
        let t2: std::rc::Rc<dyn Fn(&str) -> i64> = self.borrow().run.clone();
        t2(value)
    }
}

pub fn adder(n: i64) -> Callback1 {
    std::rc::Rc::new(move |x: i64| -> i64 {
        (crn::int(x) + n).at(12)
    })
}

pub fn capture(text: &str) -> std::rc::Rc<dyn Fn(&str) -> String> {
    let text = text.to_owned();
    std::rc::Rc::new(move |suffix: &str| -> String {
        let text = text.as_str();
        text.to_owned() + suffix
    })
}

pub fn twice(f: &Callback1) -> Callback1 {
    let both: std::rc::Rc<dyn Fn(i64) -> i64> = {
        let f = f.clone();
        std::rc::Rc::new(move |n: i64| -> i64 {
            let f = &f;
            let t3: i64 = f(n);
            f(t3)
        })
    };
    both
}

pub fn sizes() -> std::rc::Rc<dyn Fn() -> u64> {
    let n: u64 = crn::fit::<u64>(7, 27);
    std::rc::Rc::new(move || -> u64 {
        n
    })
}

pub fn fixed() -> std::rc::Rc<dyn Fn() -> i64> {
    let n: i64 = 7;
    let give: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
        n
    });
    give
}

pub fn main() {
    let n: i64 = 7;
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for _i in 0_i64..2_i64 {
        let t12: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            n
        });
        fs.push(t12);
    }
    let t14: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
        7
    });
    fs.push(t14);
    let t17: i64 = crn::item(&fs, 0, 46)();
    let t20: i64 = crn::item(&fs, 1, 46)();
    let t23: i64 = crn::item(&fs, 2, 46)();
    let t24: std::rc::Rc<dyn Fn() -> i64> = fixed();
    let t25: i64 = t24();
    let t26: std::rc::Rc<dyn Fn() -> u64> = sizes();
    println!("{} {} {} {} {}", t17, t20, t23, t25, crn::count(t26(), 46));
    let t30: std::rc::Rc<dyn Fn(&str) -> i64> = std::rc::Rc::new(move |word: &str| -> i64 {
        word.chars().count() as i64
    });
    let handler: HandlerRef = HandlerRef::new(t30);
    let t32: std::rc::Rc<dyn Fn(&str) -> i64> = handler.borrow().run.clone();
    println!("{} {}", t32("example"), handler.apply("abc"));
    let t38: std::rc::Rc<dyn Fn(i64) -> i64> = adder(3_i64);
    let t39: std::rc::Rc<dyn Fn(i64) -> i64> = twice(&t38);
    println!("{}", t39(1));
    let t43: std::rc::Rc<dyn Fn(&str) -> String> = capture("begin");
    println!("{}", t43("ning").as_str());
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

    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
        }
    }

    /// The number as an int of the size that is needed, if it is one of them.
    pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
        match T::try_from(number) {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {number} does not fit here"),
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
