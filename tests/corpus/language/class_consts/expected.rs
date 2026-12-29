// Made by Carnelian from main.crn. Change that file, not this one.

//! Class-body constant scope rules that intentionally go beyond Python's quirks.

pub const A: i64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
}

impl Base {
    pub const A: i64 = 2;

    pub const B: i64 = 6;

    pub fn tags() -> &'static Vec<String> {
        static VALUE: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| vec!["a".to_owned(), "b".to_owned()]);
        &VALUE
    }

    pub fn new() -> Self {
        Self {}
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub n: i64,
}

impl Child {
    pub const A: i64 = Base::A;

    pub const B: i64 = Base::B;

    pub fn tags() -> &'static Vec<String> {
        Base::tags()
    }

    pub const DOUBLE: i64 = 4;

    pub fn new(n: i64) -> Self {
        Self { n }
    }

    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, Child::A)
    }
}

impl Default for Child {
    fn default() -> Self {
        Self::new(Child::A)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grandchild {
    pub n: i64,
}

impl Grandchild {
    pub const DOUBLE: i64 = Child::DOUBLE;

    pub const B: i64 = Child::B;

    pub fn tags() -> &'static Vec<String> {
        Child::tags()
    }

    pub const A: i64 = 5;

    pub fn new(n: i64) -> Self {
        Self { n }
    }

    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, Grandchild::A)
    }
}

impl Default for Grandchild {
    fn default() -> Self {
        Self::new(Child::A)
    }
}

/// What every kind of `Base` can do.
pub trait AnyBase: std::fmt::Debug + AnyBaseCopy + 'static {
}

/// Lets a `Box` of any `AnyBase` be copied.
pub trait AnyBaseCopy {
    fn boxed_any_base(&self) -> Box<dyn AnyBase>;
}

impl<T: AnyBase + Clone> AnyBaseCopy for T {
    fn boxed_any_base(&self) -> Box<dyn AnyBase> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn AnyBase> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_any_base()
    }
}

impl AnyBase for Base {
}

impl AnyBase for Child {
}

impl AnyBase for Grandchild {
}

/// What every kind of `Child` can do.
pub trait AnyChild: std::fmt::Debug + AnyChildCopy + 'static {
    fn n(&self) -> i64;
    fn more(&self, x: i64) -> (i64, i64, i64);
}

/// Lets a `Box` of any `AnyChild` be copied.
pub trait AnyChildCopy {
    fn boxed_any_child(&self) -> Box<dyn AnyChild>;
}

impl<T: AnyChild + Clone> AnyChildCopy for T {
    fn boxed_any_child(&self) -> Box<dyn AnyChild> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn AnyChild> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_any_child()
    }
}

impl AnyChild for Child {
    fn n(&self) -> i64 {
        self.n
    }
    fn more(&self, x: i64) -> (i64, i64, i64) {
        Child::more(self, x)
    }
}

impl AnyChild for Grandchild {
    fn n(&self) -> i64 {
        self.n
    }
    fn more(&self, x: i64) -> (i64, i64, i64) {
        Grandchild::more(self, x)
    }
}

#[cfg(test)]
#[test]
pub fn test_class_body_const_scope() {
    crn::check(&Base::B, &6_i64, |a, b| a == b, "main.crn:25: assert Base.B == 6");
    crn::check(&Child::A, &2_i64, |a, b| a == b, "main.crn:26: assert Child.A == 2");
    crn::check(&Child::DOUBLE, &4_i64, |a, b| a == b, "main.crn:27: assert Child.DOUBLE == 4");
    crn::check(Child::tags().as_slice(), vec!["a".to_owned(), "b".to_owned()].as_slice(), |a, b| a == b, "main.crn:28: assert Child.TAGS == [\"a\", \"b\"]");
    let child = Child::new(Child::A);
    crn::check(&child.n, &2_i64, |a, b| a == b, "main.crn:30: assert child.n == 2");
    crn::check(&child.more(Child::A), &(2, 1, 2), |a, b| a == b, "main.crn:31: assert child.more() == (2, 1, 2)");
    crn::check(&Grandchild::new(Child::A).n, &2_i64, |a, b| a == b, "main.crn:32: assert Grandchild().n == 2");
    crn::check(&Grandchild::new(Child::A).more(Child::A), &(2, 1, 5), |a, b| a == b, "main.crn:33: assert Grandchild().more() == (2, 1, 5)");
}

#[allow(dead_code)]
mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// Check a pair and show both values if the comparison fails.
    #[track_caller]
    pub fn check<A: Repr + ?Sized, B: Repr + ?Sized>(
        left: &A,
        right: &B,
        holds: impl FnOnce(&A, &B) -> bool,
        line: &str,
    ) {
        assert!(holds(left, right), "{line}\n  left = {}, right = {}", repr(left), repr(right));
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

    macro_rules! tuples {
        ($($($part:ident $at:tt)*;)*) => {$(
            impl<$($part: Repr),*> Repr for ($($part,)*) {
                fn write(&self, out: &mut String) {
                    let parts: &[&dyn Repr] = &[$(&self.$at),*];
                    out.push('(');
                    for (at, part) in parts.iter().enumerate() {
                        *out += if at > 0 { ", " } else { "" };
                        part.write(out);
                    }
                    *out += if parts.len() == 1 { ",)" } else { ")" };
                }
            }
        )*};
    }

    tuples! {
        A 0;
        A 0 B 1;
        A 0 B 1 C 2;
        A 0 B 1 C 2 D 3;
        A 0 B 1 C 2 D 3 E 4;
        A 0 B 1 C 2 D 3 E 4 F 5;
        A 0 B 1 C 2 D 3 E 4 F 5 G 6;
        A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7;
    }
}
