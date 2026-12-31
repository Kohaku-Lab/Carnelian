// Made by Carnelian from main.crn. Change that file, not this one.

//! Appending directly and through an immediately written-back temporary.

pub fn add(groups: &mut carnelian_std::Dict<String, crn::Shared<Vec<i64>>>, key: &str, value: i64) {
    let t4: crn::Shared<Vec<i64>> = groups.get_or_insert_ref_with(key, || crn::shared(Vec::new())).clone();
    t4.borrow_mut().push(value);
}

pub fn main() {
    let mut groups: carnelian_std::Dict<String, crn::Shared<Vec<i64>>> = carnelian_std::Dict::new();
    for key in vec!["a".to_owned(), "b".to_owned(), "a".to_owned()].iter().map(String::as_str) {
        add(&mut groups, key, 3_i64);
    }
    let t18: crn::Shared<Vec<i64>> = groups.get_or_insert_ref_with("b", || crn::shared(Vec::new())).clone();
    t18.borrow_mut().push(42_i64);
    let t22: crn::Shared<Vec<i64>> = groups.get_or_insert_ref_with("c", || crn::shared(Vec::new())).clone();
    t22.borrow_mut().push(8_i64);
    println!("{}", crn::repr(&groups));
    let mut index: carnelian_std::Dict<i64, crn::Shared<Vec<String>>> = carnelian_std::Dict::from([(2, crn::shared(vec!["a".to_owned()]))]);
    let t30: crn::Shared<Vec<String>> = index.get_or_insert_ref_with(&2_i64, || crn::shared(Vec::new())).clone();
    t30.borrow_mut().push("b".to_owned());
    println!("{}", crn::repr(&index));
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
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

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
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
}
