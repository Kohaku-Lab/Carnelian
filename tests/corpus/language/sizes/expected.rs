// Made by Carnelian from main.crn. Change that file, not this one.

//! Numbers of a size that are known before the program runs, and in the fields of a class.

pub const ONE: i64 = 1;

pub const SMALL: u8 = 1;

pub static BYTES: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| vec![1, 255, 0]);

pub const LOWEST: i8 = -128;

pub const MAYBE: Option<u8> = Some(7);

pub const TENTH: f32 = 0.1;

pub const WIDE: f64 = 0.10000000149011612;

pub const WHOLE: f32 = 1.0;

pub const SUM: f64 = 1.1000000014901161;

pub const AGAIN: f32 = 0.1;

pub const MOST: f32 = 3.4e38;

pub const BELOW: f32 = -0.5;

pub const FIRST: Signal = Signal::Level { n: 2 };

#[derive(Clone, Debug, PartialEq, Copy, Eq, Hash)]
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
    pub parts: Vec<u8>,
}

impl State {
    pub fn new(value: i64, port: u16) -> Self {
        let step: i8 = 3;
        let mut limit: Option<u64> = None;
        let bits = crn::fit::<u64>(value, 35);
        let ratio: f32 = 1.5;
        let port_ = port;
        let parts: Vec<u8> = vec![1, 2];
        if value > 3 {
            limit = Some(5);
        }
        Self { bits, ratio, step, limit, port: port_, parts }
    }
}

pub fn tenth() -> f32 {
    let here: f32 = -0.1;
    -f64::from(here) as f32
}

pub fn main() {
    println!("{} {} {} {} {}", i64::from(SMALL), crn::repr(&*BYTES), i64::from(LOWEST), crn::repr(&MAYBE), crn::repr(&FIRST));
    println!("{} {} {} {} {}", crn::float_text(f64::from(TENTH)), crn::float_text(WIDE), crn::bool_text(WIDE == f64::from(TENTH)), crn::bool_text(tenth() == TENTH), crn::bool_text(AGAIN == TENTH));
    println!("{} {} {} {}", crn::float_text(f64::from(BELOW)), crn::float_text(f64::abs(-1.5)), crn::float_text(-crn::power(2.5, 2.0, 51)), crn::float_text(*crn::first(&[-0.5, -1.5], 51, |&a, &b| crn::order(b, a, 51))));
    println!("{} {} {} {}", crn::float_text(f64::from(WHOLE)), crn::float_text(SUM), crn::bool_text(SUM == f64::from(TENTH) + f64::from(WHOLE)), crn::bool_text(f64::from(MOST) > 3.3e38));
    for state in &vec![State::new(7, 80), State::new(1, 443)] {
        println!("{} {} {} {} {} {}", crn::count(state.bits, 55), crn::float_text(f64::from(state.ratio)), i64::from(state.step), crn::repr(&state.limit), i64::from(state.port), crn::repr(&state.parts));
    }
}

/// Each is compared in its own width, so a count beyond int does not stop the program.
pub fn room_for(count: u64, small: u8, below: i32) -> String {
    if count < 128 || 5 == count {
        return "one byte".to_owned();
    }
    if count > 0 && i64::from(small) <= 255 && small > 254 && -1 > below {
        return "all".to_owned();
    }
    if 300 != i64::from(small) { "more".to_owned() } else { "never".to_owned() }
}

mod crn {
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
    pub fn first<T>(all: &[T], line: u32, order: impl Fn(&T, &T) -> std::cmp::Ordering) -> &T {
        let best = all.iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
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

    impl Repr for f32 {
        fn write(&self, out: &mut String) {
            *out += &float_text(f64::from(*self));
        }
    }
}
