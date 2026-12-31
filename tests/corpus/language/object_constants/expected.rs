// Made by Carnelian from main.crn. Change that file, not this one.

//! Values built from fields and defaults at module scope.

std::thread_local! {
    pub static CENTER: std::mem::ManuallyDrop<PointRef> = {
        {
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }
        }
        std::mem::ManuallyDrop::new(PointRef::from(Point::new(3_i64, 4_i64)))
    };
}

std::thread_local! {
    pub static UP: std::mem::ManuallyDrop<PointRef> = {
        {
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }
        }
        std::mem::ManuallyDrop::new(PointRef::from(Point::new(2_i64, 7_i64)))
    };
}

std::thread_local! {
    pub static ROAD: std::mem::ManuallyDrop<LineRef> = {
        {
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }
        }
        std::mem::ManuallyDrop::new((|| -> LineRef {
            let t0: PointRef = CENTER.with(|one| (**one).clone());
            LineRef::from(Line::new(t0, PointRef::from(Point::new(10_i64, 20_i64)), "way".to_owned()))
        })())
    };
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

pub type PointRef = crn::Ref<Point>;

impl Point {
    pub fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }
}

impl PointRef {
    pub fn new(x: i64, y: i64) -> Self {
        Point::new(x, y).into()
    }

    pub fn total(&self) -> i64 {
        let self_ = self.borrow();
        (crn::int(self_.x) + self_.y).at(9)
    }
}

impl carnelian_std::Apart for Point {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            x: carnelian_std::Apart::apart_in(&self.x, copies),
            y: carnelian_std::Apart::apart_in(&self.y, copies),
        }
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Line {
    pub start: PointRef,
    pub end: PointRef,
    pub label: String,
}

pub type LineRef = crn::Ref<Line>;

impl Line {
    pub fn new(start: PointRef, end: PointRef, label: String) -> Self {
        Self { start, end, label }
    }
}

impl LineRef {
    pub fn new(start: PointRef, end: PointRef, label: String) -> Self {
        Line::new(start, end, label).into()
    }
}

impl carnelian_std::Apart for Line {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            start: carnelian_std::Apart::apart_in(&self.start, copies),
            end: carnelian_std::Apart::apart_in(&self.end, copies),
            label: carnelian_std::Apart::apart_in(&self.label, copies),
        }
    }
}

/// Reads immutable objects and changes a separate copy.
pub fn main() {
    let t1: PointRef = CENTER.with(|one| (**one).clone());
    println!("{} {}", t1.borrow().x, t1.borrow().y);
    let t5: PointRef = UP.with(|one| (**one).clone());
    println!("{} {}", t5.borrow().x, t5.borrow().y);
    let t9: LineRef = ROAD.with(|one| (**one).clone());
    let t11: i64 = t9.borrow().start.borrow().x;
    let t14: i64 = t9.borrow().end.borrow().y;
    println!("{} {}", t11, t14);
    println!("{}", t9.borrow().label.as_str());
    let t17: PointRef = CENTER.with(|one| (**one).clone());
    println!("{}", t17.total());
    let own: PointRef = PointRef::from(carnelian_std::Apart::apart(&*t5.borrow()));
    own.borrow_mut().x = 100;
    let t22: i64 = own.total();
    let t23: PointRef = UP.with(|one| (**one).clone());
    println!("{} {}", t22, t23.total());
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
