//! A header and typed rows written directly into one CSV document.

/// A record with a fixed header and one field per column.
pub trait ToCsv {
    /// Field names in declaration order.
    const HEADER: &'static [&'static str];

    /// Writes one record.
    fn to_csv(&self, out: &mut CsvWriter);
}

/// The output and the separators for one document.
pub struct CsvWriter {
    text: String,
    delimiter: char,
    quote: char,
    float_text: fn(f64) -> String,
    first: bool,
}

impl CsvWriter {
    /// Writes the header followed by all records, each ending with CRLF.
    pub fn encode<T: ToCsv>(
        rows: &[T],
        delimiter: &str,
        quote: &str,
        float_text: fn(f64) -> String,
    ) -> String {
        let mut out = Self {
            text: String::new(),
            delimiter: delimiter.chars().next().unwrap(),
            quote: quote.chars().next().unwrap(),
            float_text,
            first: true,
        };
        for &name in T::HEADER {
            out.field(name);
        }
        out.text.push_str("\r\n");

        for row in rows {
            out.first = true;
            row.to_csv(&mut out);
            out.text.push_str("\r\n");
        }
        out.text
    }

    /// Quotes text within the current field.
    pub fn field_text(&mut self, text: &str) {
        text.write(self);
    }

    /// Writes the separator before every field but the first.
    pub fn field<T: ToCell + ?Sized>(&mut self, value: &T) {
        if !self.first {
            self.text.push(self.delimiter);
        }
        self.first = false;
        value.write(self);
    }
}

/// A scalar that can be written in a single CSV field.
pub trait ToCell {
    /// Writes one field without its separator.
    fn write(&self, out: &mut CsvWriter);
}

impl ToCell for str {
    /// Quotes empty strings and fields containing a separator, quote or line break.
    fn write(&self, out: &mut CsvWriter) {
        if !self.is_empty() && !self.contains([out.delimiter, out.quote, '\n', '\r']) {
            out.text.push_str(self);
            return;
        }

        out.text.push(out.quote);
        for ch in self.chars() {
            if ch == out.quote {
                out.text.push(ch);
            }
            out.text.push(ch);
        }
        out.text.push(out.quote);
    }
}

impl ToCell for String {
    /// Writes a text field.
    fn write(&self, out: &mut CsvWriter) {
        self.as_str().write(out);
    }
}

impl ToCell for bool {
    /// Writes a boolean in lowercase.
    fn write(&self, out: &mut CsvWriter) {
        if *self { "true" } else { "false" }.write(out);
    }
}

impl ToCell for i64 {
    /// Writes a decimal integer.
    fn write(&self, out: &mut CsvWriter) {
        self.to_string().write(out);
    }
}

#[cfg(feature = "bigint")]
impl ToCell for crate::bigint::BigInt {
    /// Writes a decimal integer of arbitrary size.
    fn write(&self, out: &mut CsvWriter) {
        self.to_string().write(out);
    }
}

impl ToCell for f64 {
    /// Writes a floating-point number.
    fn write(&self, out: &mut CsvWriter) {
        (out.float_text)(*self).write(out);
    }
}

impl<T: ToCell> ToCell for Option<T> {
    /// Leaves the field empty for None.
    fn write(&self, out: &mut CsvWriter) {
        if let Some(value) = self {
            value.write(out);
        }
    }
}
