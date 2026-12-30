// Made by Carnelian from main.crn. Change that file, not this one.

//! Methods that types of the language get.

pub trait Shape: std::fmt::Debug + ShapeCopy + 'static {
    fn area(&self) -> f64;

    fn twice(&self) -> f64 {
        self.area() * 2.0
    }
}

/// Lets a `Box` of any `Shape` be copied.
pub trait ShapeCopy {
    fn boxed_shape(&self) -> Box<dyn Shape>;
}

impl<T: Shape + Clone> ShapeCopy for T {
    fn boxed_shape(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_shape()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tally {
    pub count: i64,
}

impl Tally {
    pub fn new(count: i64) -> Self {
        Self { count }
    }

    #[allow(dead_code)]
    pub fn enter(&mut self) {}

    pub fn exit(&mut self) {
        println!("counted {}", self.count);
    }
}

/// What this file adds to `i64`.
trait IntMethods {
    fn is_even(&self) -> bool;
    fn plus(&self, other: i64) -> i64;
}

impl IntMethods for i64 {
    fn is_even(&self) -> bool {
        (crn::int(*self) % 2).at(13) == 0
    }

    fn plus(&self, other: i64) -> i64 {
        (crn::int(*self) + other).at(16)
    }
}

/// What this file adds to `String`.
trait StrMethods {
    fn loud(&self) -> String;
    fn first_word(&self) -> String;
}

impl StrMethods for String {
    fn loud(&self) -> String {
        format!("{}!", self.to_uppercase())
    }

    fn first_word(&self) -> String {
        crn::piece(&crn::cut(self, " ", 24), 0, 24).to_owned()
    }
}

impl Shape for i64 {
    fn area(&self) -> f64 {
        (crn::int(*self) * *self).at(29) as f64
    }
}

impl Shape for String {
    fn area(&self) -> f64 {
        self.chars().count() as i64 as f64
    }
}

/// What this file adds to `f64`.
trait FloatMethods {
    fn halves(&self) -> i64;
}

impl FloatMethods for f64 {
    #[allow(unused_assignments)]
    fn halves(&self) -> i64 {
        let mut rest = *self;
        let mut held = Tally::new(0);
        let left: i64 = 'left1: {
            while rest > 1.0 {
                rest = crn::divide(rest, 2.0, 60);
                held.count = (crn::int(held.count) + 1).at(61);
            }
            break 'left1 held.count;
        };
        held.exit();
        left
    }
}

pub fn areas(shapes: &[Box<dyn Shape>]) -> Vec<f64> {
    let mut out = Vec::new();
    for shape in shapes {
        out.push(shape.area());
    }
    out
}

pub fn largest<T: Clone + Shape>(items: &[T]) -> f64 {
    let mut best = crn::best::<f64>();
    for item in items {
        best.consider(item.area(), |&a, &b| b.partial_cmp(&a));
    }
    best.finish(42)
}

pub fn main() {
    let eight = 8.0;
    println!("{}", FloatMethods::halves(&eight));
    let n = 4;
    println!("{} {} {}", crn::bool_text(IntMethods::is_even(&n)), crn::bool_text(IntMethods::is_even(&IntMethods::plus(&n, 3))), IntMethods::plus(&IntMethods::plus(&n, 1), 2));
    let text = "two words";
    println!("{} {} {}", StrMethods::loud(&text.to_owned()), StrMethods::loud(&"x".to_owned()), StrMethods::loud(&StrMethods::first_word(&text.to_owned())));
    println!("{} {} {}", crn::repr(&areas(&vec![Box::new(n) as Box<dyn Shape>, Box::new(text.to_owned()) as Box<dyn Shape>, Box::new(3_i64) as Box<dyn Shape>])), crn::float_text(largest::<i64>(&vec![1, 2, 3])), crn::float_text(largest(&vec!["a".to_owned(), "bcd".to_owned()])));
    println!("{} {}", crn::float_text(n.twice()), crn::float_text(text.to_owned().twice()));
    for word in vec!["a b".to_owned(), "c".to_owned()] {
        println!("{} {}", StrMethods::loud(&word), StrMethods::first_word(&word));
    }
}

mod crn {
    /// The first of the best items so far, and whether any comparison failed.
    pub struct Best<T> {
        item: Option<T>,
        unordered: bool,
    }

    /// Begins a search for a minimum or a maximum.
    pub fn best<T>() -> Best<T> {
        Best { item: None, unordered: false }
    }

    impl<T> Best<T> {
        /// Keeps the next item only if it comes before the current one.
        pub fn consider<R>(&mut self, item: T, order: impl Fn(&T, &T) -> R)
        where
            R: Into<Option<std::cmp::Ordering>>,
        {
            if let Some(old) = &self.item {
                match order(&item, old).into() {
                    Some(value) if value.is_lt() => {}
                    Some(_) => return,
                    None => self.unordered = true,
                }
            }
            self.item = Some(item);
        }

        /// Gives the best item, or stops if the items had no order or there were none.
        pub fn finish(self, line: u32) -> T {
            if self.unordered {
                panic!("main.crn:{line}: NaN has no order");
            }
            match self.item {
                Some(item) => item,
                None => panic!("main.crn:{line}: the list is empty"),
            }
        }
    }

    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// What stands between every `between`, or a stop that names the line when that is empty.
    pub fn cut<'a>(text: &'a str, between: &str, line: u32) -> Vec<&'a str> {
        if between.is_empty() {
            panic!("main.crn:{line}: there is nothing to split at");
        }
        text.split(between).collect()
    }

    /// `a / b`, or a stop that names the line when `b` is 0.
    pub fn divide(a: f64, b: f64, line: u32) -> f64 {
        if b == 0.0 {
            panic!("main.crn:{line}: division by zero");
        }
        a / b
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

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
        }
    }

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
        }
    }

    impl Repr for bool {
        fn write(&self, out: &mut String) {
            *out += bool_text(*self);
        }
    }

    impl Repr for String {
        fn write(&self, out: &mut String) {
            self.as_str().write(out);
        }
    }

    impl Repr for str {
        fn write(&self, out: &mut String) {
            let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

            out.push(quote);
            for one in self.chars() {
                match one {
                    '\n' => *out += "\\n",
                    '\r' => *out += "\\r",
                    '\t' => *out += "\\t",
                    '\\' => *out += "\\\\",
                    _ if one == quote => out.extend(['\\', one]),
                    _ if is_printable(one) => out.push(one),

                    '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                    '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                    _ => *out += &format!("\\U{:08x}", one as u32),
                }
            }
            out.push(quote);
        }
    }

    /// Whether a character is written as it is: all but controls, marks of format, private ones and
    /// spaces other than the one between words.
    fn is_printable(one: char) -> bool {
        !matches!(one,
            '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}'
            | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{1680}' | '\u{180e}'
            | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}' | '\u{3000}' | '\u{e000}'..='\u{f8ff}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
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

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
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

    impl<T: Repr> Repr for Box<T> {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    /// A piece, counted from the end when `at` is negative, or a stop that names the line.
    pub fn piece<'a>(all: &[&'a str], at: i64, line: u32) -> &'a str {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(piece) => piece,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }
}
