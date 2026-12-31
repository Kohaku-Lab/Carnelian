// Made by Carnelian from main.crn. Change that file, not this one.

//! Numbers of a size that are known before the program runs, and in the fields of a class.

pub const ONE: i64 = 1;

pub const SMALL: u8 = 1;

std::thread_local! {
    pub static BYTES: std::mem::ManuallyDrop<crn::Shared<Vec<u8>>> = {
        {
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }
        }
        std::mem::ManuallyDrop::new(crn::shared(vec![crn::fit::<u8>(1, 5), crn::fit::<u8>(255, 5), crn::fit::<u8>(0, 5)]))
    };
}

pub const LOWEST: i8 = -128;

pub const MAYBE: Option<u8> = Some(7);

pub const TENTH: f32 = 0.10000000149011612;

pub const WIDE: f64 = 0.10000000149011612;

pub const WHOLE: f32 = 1.0;

pub const SUM: f64 = 1.1000000014901161;

pub const AGAIN: f32 = 0.10000000149011612;

pub const MOST: f32 = 3.3999999521443642e38;

pub const BELOW: f32 = -0.5;

pub const FIRST: Signal = Signal::Level { n: 2 };

#[derive(Eq, Clone, Debug, Copy, PartialEq, Hash)]
pub enum Signal {
    Level { n: u8 },
}

impl crn::Repr for Signal {
    fn write(&self, out: &mut String) {
        match self {
            Self::Level { n } => {
                *out += "Signal.Level(";
                *out += "n=";
                crn::Repr::write(n, out);
                *out += ")";
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub bits: u64,
    pub ratio: f32,
    pub step: i8,
    pub limit: Option<u64>,
    pub port: u16,
    pub parts: crn::Shared<Vec<u8>>,
}

pub type StateRef = crn::Ref<State>;

impl State {
    pub fn new(value: i64, port: u16) -> Self {
        let step: i8 = crn::fit::<i8>(3, 29);
        let mut limit: Option<u64> = None;
        let bits: u64 = crn::fit::<u64>(value, 35);
        let ratio: f32 = 1.5_f64 as f32;
        let port_: u16 = port;
        let parts: Vec<u8> = vec![crn::fit::<u8>(1, 38), crn::fit::<u8>(2, 38)];
        if value > 3 {
            limit = Some(crn::fit::<u64>(5, 40));
        }
        State { bits, ratio, step, limit, port: port_, parts: crn::shared(parts) }
    }
}

impl StateRef {
    pub fn new(value: i64, port: u16) -> Self {
        State::new(value, port).into()
    }
}

pub fn tenth() -> f32 {
    let here: f32 = -0.1_f64 as f32;
    -here
}

pub fn main() {
    let t2: i64 = SMALL as i64;
    let t3: crn::Shared<Vec<u8>> = BYTES.with(|one| (**one).clone());
    let t5: i64 = LOWEST as i64;
    let t6: Option<u8> = MAYBE;
    let t7: Signal = FIRST;
    println!("{} {} {} {} {}", t2, crn::repr(&t3), t5, crn::repr(&t6), crn::repr(&t7));
    let t9: f64 = TENTH as f64;
    let t10: f64 = WIDE;
    let t14: bool = WIDE == TENTH as f64;
    let t17: bool = tenth() == TENTH;
    let t20: bool = AGAIN == TENTH;
    println!("{} {} {} {} {}", crn::float_text(t9), crn::float_text(t10), crn::bool_text(t14), crn::bool_text(t17), crn::bool_text(t20));
    let t22: f64 = BELOW as f64;
    let t24: f64 = f64::abs(-1.5_f64);
    let t28: f64 = -crn::power(2.5_f64, 2.0_f64, 51);
    let t31: f64 = crn::first(&[-0.5, -1.5], 51, |a, b| crn::order(*b, *a, 51)).clone();
    println!("{} {} {} {}", crn::float_text(t22), crn::float_text(t24), crn::float_text(t28), crn::float_text(t31));
    let t33: f64 = WHOLE as f64;
    let t34: f64 = SUM;
    let t41: bool = SUM == ((TENTH as f64) + (WHOLE as f64));
    let t45: bool = (MOST as f64) > 3.3e38;
    println!("{} {} {} {}", crn::float_text(t33), crn::float_text(t34), crn::bool_text(t41), crn::bool_text(t45));
    let t49: State = State::new(7_i64, crn::fit::<u16>(80, 54));
    let t53: State = State::new(1_i64, crn::fit::<u16>(443, 54));
    for state in vec![StateRef::from(t49), StateRef::from(t53)].iter() {
        let t62: u64 = state.borrow().bits;
        let t63: i64 = crn::count(t62, 55);
        let t65: f64 = state.borrow().ratio as f64;
        let t67: i64 = state.borrow().step as i64;
        let t68: Option<u64> = state.borrow().limit;
        let t70: i64 = state.borrow().port as i64;
        let state = state.borrow();
        let t71: &crn::Shared<Vec<u8>> = &state.parts;
        println!("{} {} {} {} {} {}", t63, crn::float_text(t65), t67, crn::repr(&t68), t70, crn::repr(t71));
    }
}

/// Each is compared in its own width, so a count beyond int does not stop the program.
pub fn room_for(count: u64, small: u8, below: i32) -> String {
    if count < crn::fit::<u64>(128, 60) || crn::fit::<u64>(5, 60) == count {
        return "one byte".to_owned();
    }
    let t13: bool = count > crn::fit::<u64>(0, 62) && (small as i64) <= 255;
    let t12: bool = t13 && small > crn::fit::<u8>(254, 62);
    if t12 && crn::fit::<i32>(-1, 62) > below {
        return "all".to_owned();
    }
    (if 300 != small as i64 { "more" } else { "never" }).to_owned()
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

    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
        }
    }

    /// The first value that no other comes before, or a stop that names the line when there is none.
    pub fn first<T: Copy>(all: impl IntoIterator<Item = T>, line: u32, order: impl Fn(T, T) -> std::cmp::Ordering) -> T {
        let best = all.into_iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
        match best {
            Some(best) => best,
            None => panic!("main.crn:{line}: the list is empty"),
        }
    }

    /// The number as an int of the size that is needed, if it is one of them.
    pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
        match T::try_from(number) {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {number} does not fit here"),
        }
    }

    /// The shortest text that is read as the same float again.
    pub fn float_text(number: f64) -> String {
        if !number.is_finite() {
            return number.to_string().to_lowercase();
        }

        // As few digits as are needed. Of two texts that are as near, the last digit is even.
        let mut text = format!("{number:e}");
        let count = text.bytes().filter(u8::is_ascii_digit).count();
        let end = text.find('e').map_or(0, |at| text[at..].bytes().filter(u8::is_ascii_digit).count());
        let even = format!("{number:.*e}", count - end - 1);
        if even.parse() == Ok(number) {
            text = even;
        }

        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let power: i32 = power.parse().unwrap_or(0);

        if !(-4..16).contains(&power) {
            let sign = if power < 0 { '-' } else { '+' };
            return format!("{digits}e{sign}{:02}", power.abs());
        }
        let behind = (count - end) as i32 - 1 - power;
        format!("{number:.*}", behind.max(1) as usize)
    }

    /// The order of two floats, or a stop that names the line when one is NaN.
    pub fn order(a: f64, b: f64, line: u32) -> std::cmp::Ordering {
        match a.partial_cmp(&b) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
        }
    }

    /// `a` to the power of `b`, or a stop that names the line when that is no float.
    pub fn power(a: f64, b: f64, line: u32) -> f64 {
        let result = a.powf(b);

        if a == 0.0 && b < 0.0 {
            panic!("main.crn:{line}: division by zero");
        }
        if result.is_nan() && !a.is_nan() && !b.is_nan() {
            panic!("main.crn:{line}: a number below 0 has no such power");
        }
        if result.is_infinite() && a.is_finite() && b.is_finite() {
            panic!("main.crn:{line}: the result does not fit into float");
        }
        result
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

    impl<T: Repr> Repr for [T] {
        fn write(&self, out: &mut String) {
            out.push('[');
            for (at, one) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                one.write(out);
            }
            out.push(']');
        }
    }

    impl<T: Repr> Repr for Vec<T> {
        fn write(&self, out: &mut String) {
            self.as_slice().write(out);
        }
    }

    impl<T: Repr> Repr for Option<T> {
        fn write(&self, out: &mut String) {
            match self {
                Some(one) => one.write(out),
                None => *out += "None",
            }
        }
    }

    impl<T: Repr> Repr for Shared<T> {
        fn write(&self, out: &mut String) {
            self.borrow().write(out);
        }
    }

    macro_rules! sized {
        ($($ty:ty)*) => {$(
            impl Repr for $ty {
                fn write(&self, out: &mut String) {
                    *out += &self.to_string();
                }
            }
        )*};
    }

    sized! { i8 i16 i32 u8 u16 u32 u64 usize }
}
