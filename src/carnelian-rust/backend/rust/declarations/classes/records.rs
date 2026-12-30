//! The Rust implementations for reading and writing public fields of a class.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::Struct;

/// Writes just the directions a program uses.
pub fn records(out: &mut Rust, class: &Struct) {
    if class.record.parser.is_some() {
        return super::fields::scalar(out, &class.name, &class.record, &[], class.span);
    }

    if class.record.from_json {
        read_json(out, class);
    }
    if class.record.to_json {
        write_json(out, class);
    }
    if class.record.from_csv {
        read_csv(out, class);
    }
    if class.record.to_csv {
        write_csv(out, class);
    }
}

/// Matches input keys by name and constructs the object in declaration order.
fn read_json(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    let fields = &class.record.fields;
    line(0, &format!("\nimpl carnelian_std::FromJson for {} {{", class.name));
    line(1, "fn from_json(input: &mut carnelian_std::JsonReader<'_>, start: usize, token: carnelian_std::JsonToken<'_>) -> Result<Self, carnelian_std::FieldError> {");
    line(2, "if !matches!(token, carnelian_std::JsonToken::Object) {");
    line(3, "return Err(token.expected(start, \"object\"));");
    line(2, "}");

    for field in fields {
        line(2, &format!("let mut field_{} = None;", field.name));
    }
    line(2, "input.object(|row, key| match key {");
    for field in fields {
        let name = &field.name;
        line(3, &format!("{name:?} => row.field(&mut field_{name}),"));
    }
    line(3, "_ => Ok(false),");
    line(2, "})?;");

    line(2, "Ok(Self::new(");
    for field in fields {
        let name = &field.name;
        let expression = match &field.default {
            Some(expr) => format!("field_{name}.unwrap_or_else(|| {})", value(expr, 3)),
            None => format!("carnelian_std::JsonReader::required(field_{name}, start, {name:?})?"),
        };
        line(3, &format!("{expression},"));
    }
    line(2, "))");
    line(1, "}");
    line(0, "}");
}

/// Writes public fields in declaration order under their Carnelian names.
fn write_json(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    line(0, &format!("\nimpl carnelian_std::ToJson for {} {{", class.name));
    line(1, "fn to_json(&self, out: &mut carnelian_std::JsonWriter) {");
    line(2, "out.object(|out| {");

    for field in &class.record.fields {
        line(3, &format!("out.field({:?}, &self.{});", field.name, field.rust));
    }
    line(2, "});");
    line(1, "}");
    line(0, "}");
}

/// Constructs an object from the column positions selected by the CSV header.
fn read_csv(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    line(0, &format!("\nimpl carnelian_std::FromCsv for {} {{", class.name));
    line(1, "const COLUMNS: &'static [(&'static str, bool)] = &[");
    for field in &class.record.fields {
        let required = field.default.is_none() && !field.optional;
        line(2, &format!("({:?}, {required}),", field.name));
    }
    line(1, "];");

    line(
        1,
        "fn from_csv(row: &carnelian_std::CsvRow<'_>) -> Result<Self, carnelian_std::CsvError> {",
    );
    line(2, "Ok(Self::new(");

    for (i, field) in class.record.fields.iter().enumerate() {
        let expression = match &field.default {
            Some(expr) => format!("row.get_or({i}, || {})?", value(expr, 3)),
            None if field.optional => format!("row.get_or({i}, || None)?"),
            None => format!("row.get({i})?"),
        };
        line(3, &format!("{expression},"));
    }
    line(2, "))");
    line(1, "}");
    line(0, "}");
}

/// Writes a header even when the list contains no records.
fn write_csv(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    let names: Vec<_> = class.record.fields.iter().map(|field| &field.name).collect();
    line(0, &format!("\nimpl carnelian_std::ToCsv for {} {{", class.name));
    line(1, &format!("const HEADER: &'static [&'static str] = &{names:?};"));
    line(1, "fn to_csv(&self, out: &mut carnelian_std::CsvWriter) {");

    for field in &class.record.fields {
        line(2, &format!("out.field(&self.{});", field.rust));
    }
    line(1, "}");
    line(0, "}");
}
