//! Compact and indented JSON written to a single string.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::Write;
use std::rc::Rc;

use crate::Dict;

/// A value that writes itself as JSON.
pub trait ToJson {
    /// Appends this value to the document.
    fn to_json(&self, out: &mut JsonWriter);
}

/// A document and its indentation settings.
pub struct JsonWriter {
    text: String,
    indent: Option<usize>,
    float_text: fn(f64) -> String,
    depth: usize,
    /// Shared values on the path from the root to the current item.
    active: HashSet<usize>,
}

impl JsonWriter {
    /// Returns the complete document for a value.
    pub fn encode(
        value: &impl ToJson,
        indent: Option<i64>,
        float_text: fn(f64) -> String,
    ) -> String {
        let indent = indent.map(|n| n.max(0) as usize);
        let mut out =
            Self { text: String::new(), indent, float_text, depth: 0, active: HashSet::new() };

        value.to_json(&mut out);
        out.text
    }

    /// Writes what stands at `address` and has several names. It cannot be inside itself.
    pub(crate) fn shared(&mut self, address: usize, value: &impl ToJson) {
        assert!(self.active.insert(address), "JSON cannot contain a value inside itself");
        value.to_json(self);
        self.active.remove(&address);
    }

    /// Appends a null value.
    pub fn null(&mut self) {
        self.text.push_str("null");
    }

    /// Begins a new line in a pretty-printed document.
    fn newline(&mut self) {
        if let Some(indent) = self.indent {
            self.text.push('\n');
            self.text.extend(std::iter::repeat_n(' ', self.depth * indent));
        }
    }

    /// Writes a list or object and its delimiters.
    fn container(&mut self, start: char, end: char, body: impl FnOnce(&mut Self)) {
        self.text.push(start);
        self.depth += 1;
        body(self);
        self.depth -= 1;
        if !self.text.ends_with(start) {
            self.newline();
        }
        self.text.push(end);
    }

    /// Writes one object in field order.
    pub fn object(&mut self, body: impl FnOnce(&mut Self)) {
        self.container('{', '}', body);
    }

    /// Writes an object member and its value.
    pub fn field(&mut self, name: &str, value: &impl ToJson) {
        if !self.text.ends_with('{') {
            self.text.push(',');
        }
        self.newline();
        self.quoted(name);
        self.text.push_str(if self.indent.is_some() { ": " } else { ":" });
        value.to_json(self);
    }

    /// Writes a quoted string with the required JSON escapes.
    pub fn quoted(&mut self, text: &str) {
        self.text.push('"');
        let mut start = 0;
        for (at, &byte) in text.as_bytes().iter().enumerate() {
            if byte > 31 && byte != b'"' && byte != b'\\' {
                continue;
            }
            self.text.push_str(&text[start..at]);
            start = at + 1;

            match byte {
                b'"' => self.text.push_str("\\\""),
                b'\\' => self.text.push_str("\\\\"),
                b'\t' => self.text.push_str("\\t"),
                b'\n' => self.text.push_str("\\n"),
                b'\r' => self.text.push_str("\\r"),
                8 => self.text.push_str("\\b"),
                12 => self.text.push_str("\\f"),
                _ => write!(self.text, "\\u{byte:04x}").unwrap(),
            }
        }

        self.text.push_str(&text[start..]);
        self.text.push('"');
    }
}

impl ToJson for String {
    /// Writes a string with its quotes.
    fn to_json(&self, out: &mut JsonWriter) {
        out.quoted(self);
    }
}

impl ToJson for bool {
    /// Writes true or false.
    fn to_json(&self, out: &mut JsonWriter) {
        out.text.push_str(if *self { "true" } else { "false" });
    }
}

impl ToJson for i32 {
    /// Writes an exact decimal integer.
    fn to_json(&self, out: &mut JsonWriter) {
        i64::from(*self).to_json(out);
    }
}

impl ToJson for f32 {
    /// Writes the rounded value at the same precision as its text representation.
    fn to_json(&self, out: &mut JsonWriter) {
        f64::from(*self).to_json(out);
    }
}

impl ToJson for i64 {
    /// Writes an exact decimal integer.
    fn to_json(&self, out: &mut JsonWriter) {
        write!(out.text, "{self}").unwrap();
    }
}

#[cfg(feature = "bigint")]
impl ToJson for crate::bigint::BigInt {
    /// Writes every digit as a JSON integer.
    fn to_json(&self, out: &mut JsonWriter) {
        write!(out.text, "{self}").unwrap();
    }
}

impl ToJson for f64 {
    /// Writes a finite number with a decimal point or an exponent.
    fn to_json(&self, out: &mut JsonWriter) {
        assert!(self.is_finite(), "JSON has no way to write {self}");
        let start = out.text.len();
        write!(out.text, "{self:?}").unwrap();
        let digits = &out.text[start..];

        if digits.contains('e') {
            out.text.truncate(start);
            out.text.push_str(&(out.float_text)(*self));
        } else if digits.as_bytes().last().unwrap() % 2 == 1 {
            // Round equally short decimals to an even last digit.
            let places = digits.split_once('.').unwrap().1.len();
            out.text.truncate(start);
            write!(out.text, "{self:.places$}").unwrap();
        }
    }
}

impl<T: ToJson> ToJson for Option<T> {
    /// Writes null for an absent value.
    fn to_json(&self, out: &mut JsonWriter) {
        match self {
            Some(value) => value.to_json(out),
            None => out.null(),
        }
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    /// Writes list items in their original order.
    fn to_json(&self, out: &mut JsonWriter) {
        out.container('[', ']', |out| {
            for (at, value) in self.iter().enumerate() {
                if at > 0 {
                    out.text.push(',');
                }
                out.newline();
                value.to_json(out);
            }
        });
    }
}

impl<T: ToJson> ToJson for Dict<String, T> {
    /// Writes keys and values in insertion order.
    fn to_json(&self, out: &mut JsonWriter) {
        out.object(|out| {
            for (key, value) in self {
                out.field(key, value);
            }
        });
    }
}

impl<T: ToJson> ToJson for Rc<RefCell<T>> {
    /// Writes a shared value without copying its contents.
    fn to_json(&self, out: &mut JsonWriter) {
        if Rc::strong_count(self) == 1 {
            return self.borrow().to_json(out);
        }

        out.shared(Rc::as_ptr(self).addr(), &*self.borrow());
    }
}

impl<T: ToJson> ToJson for Box<T> {
    /// Writes the value held in the box.
    fn to_json(&self, out: &mut JsonWriter) {
        self.as_ref().to_json(out);
    }
}
