// Made by Carnelian from main.crn. Change that file, not this one.

//! Every loop iteration has its own bindings for the callbacks it makes.

pub fn late() -> Vec<std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>> {
    let mut out = Vec::new();
    for i in 0..3_i64 {
        out.push(std::sync::Arc::new(move |x: i64| -> i64 {
            (crn::int(x) + i).at(5)
        }) as std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>);
    }
    out
}

pub fn loop_local() {
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    for i in 0..3_i64 {
        let n = (crn::int(i) * 2).at(11);
        fs.push(std::sync::Arc::new(move || -> i64 {
            n
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
    }
    println!("{} {} {}", (crn::item(&fs, 0, 13))(), (crn::item(&fs, 1, 13))(), (crn::item(&fs, 2, 13))());
}

pub fn while_local() {
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    let mut i = 0;
    while i < 3 {
        let n = (crn::int(i) * 2).at(20);
        fs.push(std::sync::Arc::new(move || -> i64 {
            n
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
        i = (crn::int(i) + 1).at(22);
    }
    println!("{} {} {}", (crn::item(&fs, 0, 23))(), (crn::item(&fs, 1, 23))(), (crn::item(&fs, 2, 23))());
}

pub fn loop_def() {
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    for i in 0..3_i64 {
        let n = (crn::int(i) * 2).at(29);
        let give = std::sync::Arc::new(move || -> i64 {
            n
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>;
        fs.push(give);
    }
    println!("{} {} {}", (crn::item(&fs, 0, 35))(), (crn::item(&fs, 1, 35))(), (crn::item(&fs, 2, 35))());
}

pub fn loop_pair() {
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    for (i, word) in (0_i64..).zip(vec!["a".to_owned(), "bb".to_owned(), "ccc".to_owned()].into_iter()) {
        let a = word.chars().count() as i64;
        let b = i;
        fs.push(std::sync::Arc::new(move || -> i64 {
            (crn::int(a) * 10 + b).at(42)
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
    }
    println!("{} {} {}", (crn::item(&fs, 0, 43))(), (crn::item(&fs, 1, 43))(), (crn::item(&fs, 2, 43))());
}

pub fn nested() {
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    for i in 0..3_i64 {
        let n = (crn::int(i) * 2).at(49);
        for j in 0..2_i64 {
            fs.push(std::sync::Arc::new(move || -> i64 {
                (crn::int(n) + j).at(51)
            }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
        }
    }
    println!("{}", crn::repr(&({
        let mut out = Vec::new();
        for f in &fs {
            out.push(f());
        }
        out
    })));
}

pub fn main() {
    loop_local();
    while_local();
    loop_def();
    loop_pair();
    nested();
    println!("{}", crn::repr(&({
        let mut out = Vec::new();
        for f in late() {
            out.push(f(1));
        }
        out
    })));
    let mut fs = Vec::<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>::new();
    for i in 0..3_i64 {
        fs.push(std::sync::Arc::new(move || -> i64 {
            i
        }) as std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);
    }
    println!("{} {} {}", (crn::item(&fs, 0, 65))(), (crn::item(&fs, 1, 65))(), (crn::item(&fs, 2, 65))());
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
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
}
