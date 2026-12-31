// Made by Carnelian from main.crn. Change that file, not this one.

//! Methods that types of the language get.

pub trait Shape: std::fmt::Debug + 'static {
    fn area(&self) -> f64;

    fn twice(&self) -> f64 {
        self.area() * 2.0_f64
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Tally {
    pub count: i64,
}

pub type TallyRef = crn::Ref<Tally>;

impl Tally {
    pub fn new(count: i64) -> Self {
        Self { count }
    }
}

impl TallyRef {
    pub fn new(count: i64) -> Self {
        Tally::new(count).into()
    }

    #[allow(dead_code)]
    pub fn enter(&self) {}

    pub fn exit(&self) {
        let t2: i64 = self.borrow().count;
        println!("counted {}", t2);
    }
}

/// What this file adds to `i64`.
trait IntMethods {
    fn is_even(&self) -> bool;
    fn plus(&self, other: i64) -> i64;
}

impl IntMethods for i64 {
    fn is_even(&self) -> bool {
        let this = *self;
        (crn::int(this) % 2_i64).at(13) == 0
    }

    fn plus(&self, other: i64) -> i64 {
        let this = *self;
        (crn::int(this) + other).at(16)
    }
}

/// What this file adds to `String`.
trait StrMethods {
    fn loud(&self) -> String;
    fn first_word(&self) -> String;
}

impl StrMethods for String {
    fn loud(&self) -> String {
        self.to_uppercase() + "!"
    }

    fn first_word(&self) -> String {
        crn::item(&crn::split_n(self, Some(" ".to_owned()).as_deref(), -1, false, 24), 0, 24).to_owned()
    }
}

impl Shape for i64 {
    fn area(&self) -> f64 {
        let this = *self;
        (crn::int(this) * this).at(29) as f64
    }
}

impl Shape for String {
    fn area(&self) -> f64 {
        (self.chars().count() as i64) as f64
    }
}

/// What this file adds to `f64`.
trait FloatMethods {
    fn halves(&self) -> i64;
}

impl FloatMethods for f64 {
    fn halves(&self) -> i64 {
        let this = *self;
        let mut rest: f64 = this;
        let held: TallyRef = TallyRef::new(0_i64);
        let tally: TallyRef = held.clone();
        while rest > 1.0 {
            rest = crn::divide(rest, 2.0_f64, 60);
            {
                let count = &mut tally.borrow_mut().count;
                *count = (crn::int(*count) + 1_i64).at(61);
            }
        }
        let given = tally.borrow().count;
        held.exit();
        given
    }
}

pub fn areas(shapes: &[std::rc::Rc<dyn Shape>]) -> Vec<f64> {
    shapes.iter().map(|shape| shape.area()).collect()
}

pub fn largest<T: Clone + Shape>(items: &[T]) -> f64 {
    let t2: Vec<f64> = items.iter().map(|item| item.area()).collect();
    crn::first(&t2, 42, |a, b| crn::order(*b, *a, 42)).clone()
}

pub fn main() {
    let eight: f64 = 8.0;
    println!("{}", eight.halves());
    let n: i64 = 4;
    let t7: bool = n.is_even();
    let t10: bool = n.plus(3).is_even();
    let t14: i64 = n.plus(1).plus(2);
    println!("{} {} {}", crn::bool_text(t7), crn::bool_text(t10), t14);
    let text: &str = "two words";
    println!("{} {} {}", text.to_owned().loud().as_str(), "x".to_owned().loud().as_str(), text.to_owned().first_word().loud().as_str());
    let t21: std::rc::Rc<dyn Shape> = std::rc::Rc::<i64>::new(n) as std::rc::Rc<dyn Shape>;
    let t22: std::rc::Rc<dyn Shape> = std::rc::Rc::new(text.to_owned()) as std::rc::Rc<dyn Shape>;
    let t24: std::rc::Rc<dyn Shape> = std::rc::Rc::<i64>::new(3_i64) as std::rc::Rc<dyn Shape>;
    let t25: Vec<std::rc::Rc<dyn Shape>> = vec![t21, t22, t24];
    let t27: Vec<f64> = areas(&t25);
    let t32: f64 = largest(&vec![1, 2, 3]);
    let t36: f64 = largest(&vec!["a".to_owned(), "bcd".to_owned()]);
    println!("{} {} {}", crn::repr(&t27), crn::float_text(t32), crn::float_text(t36));
    let t37: f64 = n.twice();
    let t38: f64 = text.to_owned().twice();
    println!("{} {}", crn::float_text(t37), crn::float_text(t38));
    for word in vec!["a b".to_owned(), "c".to_owned()].iter().map(String::as_str) {
        println!("{} {}", word.to_owned().loud().as_str(), word.to_owned().first_word().as_str());
    }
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

    /// `a / b`, or a stop that names the line when `b` is 0.
    pub fn divide(a: f64, b: f64, line: u32) -> f64 {
        if b == 0.0 {
            panic!("main.crn:{line}: division by zero");
        }
        a / b
    }

    /// The first value that no other comes before, or a stop that names the line when there is none.
    pub fn first<T: Copy>(all: impl IntoIterator<Item = T>, line: u32, order: impl Fn(T, T) -> std::cmp::Ordering) -> T {
        let best = all.into_iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
        match best {
            Some(best) => best,
            None => panic!("main.crn:{line}: the list is empty"),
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

    /// `a / b`, rounded down.
    fn whole_part(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let whole = a.checked_div(b).ok_or(TOO_LARGE)?;
        Ok(if a % b != 0 && (a < 0) != (b < 0) { whole - 1 } else { whole })
    }

    /// What is left of `a` after that, which has the sign of `b`.
    fn rest(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let rest = a.wrapping_rem(b);
        Ok(if rest != 0 && (rest < 0) != (b < 0) { rest + b } else { rest })
    }

    steps! {
        Div div whole_part;
        Rem rem rest;
    }

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }

    /// The order of two floats, or a stop that names the line when one is NaN.
    pub fn order(a: f64, b: f64, line: u32) -> std::cmp::Ordering {
        match a.partial_cmp(&b) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
        }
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

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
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

    impl<T: Repr> Repr for Shared<T> {
        fn write(&self, out: &mut String) {
            self.borrow().write(out);
        }
    }

    /// Splits `text` at `between` (or whitespace when `None`), at most `max` times.
    pub fn split_n(
        text: &str,
        between: Option<&str>,
        max: i64,
        from_right: bool,
        line: u32,
    ) -> Vec<String> {
        let Some(sep) = between else {
            return split_space_n(text, max, from_right);
        };

        if sep.is_empty() {
            panic!("main.crn:{line}: there is nothing to split at");
        }

        let limit = usize::try_from(max).map_or(usize::MAX, |max| max.saturating_add(1));
        if !from_right {
            return text.splitn(limit, sep).map(String::from).collect();
        }
        let mut out: Vec<String> = text.rsplitn(limit, sep).map(String::from).collect();
        out.reverse();
        out
    }

    /// Splits `text` on runs of whitespace from either side, at most `max` times.
    fn split_space_n(text: &str, max: i64, from_right: bool) -> Vec<String> {
        if max < 0 {
            return words(text).into_iter().map(String::from).collect();
        }

        let is_space = |one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one);
        let mut out = Vec::new();
        let mut left = if from_right {
            text.trim_end_matches(is_space)
        } else {
            text.trim_start_matches(is_space)
        };

        for _ in 0..max {
            let found = if from_right { left.rfind(is_space) } else { left.find(is_space) };
            let Some(at) = found else { break };

            if from_right {
                let len = left[at..].chars().next().map_or(1, char::len_utf8);
                out.push(left[at + len..].to_owned());
                left = left[..at].trim_end_matches(is_space);
            } else {
                out.push(left[..at].to_owned());
                left = left[at..].trim_start_matches(is_space);
            }
        }

        if !left.is_empty() {
            out.push(left.to_owned());
        }
        if from_right {
            out.reverse();
        }
        out
    }

    /// The pieces of a text between its space.
    pub fn words(text: &str) -> Vec<&str> {
        let is_space = |one: char| match one {
            '\t'..='\r' | '\x1c'..=' ' => true,
            _ => one > '\x7f' && one.is_whitespace(),
        };

        // Most lines have no more words than there is room for here.
        let (mut found, mut from) = (Vec::with_capacity(8), 0);
        for (at, one) in text.char_indices().filter(|(_, one)| is_space(*one)) {
            if from < at {
                found.push(&text[from..at]);
            }
            from = at + one.len_utf8();
        }
        if from < text.len() {
            found.push(&text[from..]);
        }
        found
    }
}
