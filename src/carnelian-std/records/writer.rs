//! Compact and indented JSON written to a single string.

use std::fmt::Write;

use crate::Dict;

/// A value that writes itself as JSON.
pub trait ToRow {
    /// Appends this value to the document.
    fn to_row(&self, out: &mut JsonWriter);
}

/// A document and its indentation settings.
pub struct JsonWriter {
    text: String,
    indent: Option<usize>,
    float_text: fn(f64) -> String,
    depth: usize,
}

impl JsonWriter {
    /// Returns the complete document for a value.
    pub fn encode(
        value: &impl ToRow,
        indent: Option<i64>,
        float_text: fn(f64) -> String,
    ) -> String {
        let indent = indent.map(|n| n.max(0) as usize);
        let mut out = Self { text: String::new(), indent, float_text, depth: 0 };

        value.to_row(&mut out);
        out.text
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
    pub fn field(&mut self, name: &str, value: &impl ToRow) {
        if !self.text.ends_with('{') {
            self.text.push(',');
        }
        self.newline();
        self.quoted(name);
        self.text.push_str(if self.indent.is_some() { ": " } else { ":" });
        value.to_row(self);
    }

    /// Writes a quoted string with the required JSON escapes.
    fn quoted(&mut self, text: &str) {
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

impl ToRow for String {
    /// Writes a string with its quotes.
    fn to_row(&self, out: &mut JsonWriter) {
        out.quoted(self);
    }
}

impl ToRow for bool {
    /// Writes true or false.
    fn to_row(&self, out: &mut JsonWriter) {
        out.text.push_str(if *self { "true" } else { "false" });
    }
}

impl ToRow for i64 {
    /// Writes an exact decimal integer.
    fn to_row(&self, out: &mut JsonWriter) {
        write!(out.text, "{self}").unwrap();
    }
}

impl ToRow for f64 {
    /// Writes a finite number with a decimal point or an exponent.
    fn to_row(&self, out: &mut JsonWriter) {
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

impl<T: ToRow> ToRow for Option<T> {
    /// Writes null for an absent value.
    fn to_row(&self, out: &mut JsonWriter) {
        match self {
            Some(value) => value.to_row(out),
            None => out.null(),
        }
    }
}

impl<T: ToRow> ToRow for Vec<T> {
    /// Writes list items in their original order.
    fn to_row(&self, out: &mut JsonWriter) {
        out.container('[', ']', |out| {
            for (at, value) in self.iter().enumerate() {
                if at > 0 {
                    out.text.push(',');
                }
                out.newline();
                value.to_row(out);
            }
        });
    }
}

impl<T: ToRow> ToRow for Dict<String, T> {
    /// Writes keys and values in insertion order.
    fn to_row(&self, out: &mut JsonWriter) {
        out.object(|out| {
            for (key, value) in self {
                out.field(key, value);
            }
        });
    }
}

impl<T: ToRow> ToRow for Box<T> {
    /// Writes the value held in the box.
    fn to_row(&self, out: &mut JsonWriter) {
        self.as_ref().to_row(out);
    }
}
