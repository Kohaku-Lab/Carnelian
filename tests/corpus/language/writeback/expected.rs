// Made by Carnelian from main.crn. Change that file, not this one.

//! Appending directly and through an immediately written-back temporary.

pub fn add(groups: &mut carnelian_std::Dict<String, Vec<i64>>, key: &str, value: i64) {
    groups.get_or_insert_with(key.to_owned(), Vec::new).push(value);
}

pub fn main() {
    let mut groups = carnelian_std::Dict::<String, Vec<i64>>::new();
    for key in vec!["a".to_owned(), "b".to_owned(), "a".to_owned()] {
        add(&mut groups, &key, 3);
    }
    groups.get_or_insert_with("b".to_owned(), Vec::new).push(42);
    groups.get_or_insert_with("c".to_owned(), Vec::new).push(8);
    println!("{}", crn::repr(&groups));
    let mut index = carnelian_std::Dict::from([(2, vec!["a".to_owned()])]);
    index.get_or_insert_with(2, Vec::new).push("b".to_owned());
    println!("{}", crn::repr(&index));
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

    impl<K: Repr, V: Repr> Repr for carnelian_std::Dict<K, V> {
        fn write(&self, out: &mut String) {
            out.push('{');
            for (at, (key, value)) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                key.write(out);
                *out += ": ";
                value.write(out);
            }
            out.push('}');
        }
    }
}
