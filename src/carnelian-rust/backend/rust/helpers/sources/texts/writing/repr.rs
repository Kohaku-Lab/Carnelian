//! Lists and objects as text.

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

/// Whether a character can be seen, or is the space between words.
fn is_printable(one: char) -> bool {
    let escaped = format!("a{one}").escape_debug().count();
    escaped == 2 || matches!(one, '\'' | '"')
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
