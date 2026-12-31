//! The Rust implementations for reading and writing public fields of a class.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::Struct;

/// Writes just the directions a program uses.
pub fn records(out: &mut Rust, class: &Struct) {
    // What is written for a handle is for the one that knows the class.
    let exact = &Struct { name: class.exact.clone(), ..class.clone() };
    if class.record.parser.is_some() {
        return super::fields::scalar(
            out,
            &class.name,
            &class.written,
            &class.record,
            &[],
            class.span,
        );
    }

    if class.record.from_json {
        read_json(out, class);
    }
    if class.record.to_json {
        write_json(out, exact);
    }

    if class.record.from_csv {
        read_row(out, class, "Csv", "csv", "");
    }
    if class.record.from_sqlite {
        read_row(out, class, "Sqlite", "sqlite", "sqlite::");
    }
    if class.record.to_csv {
        write_csv(out, exact);
    }
}

/// Matches input keys by name and constructs the object in declaration order.
fn read_json(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    let fields = &class.record.fields;
    let method = "fn from_json(input: &mut carnelian_std::JsonReader<'_>, start: usize, token: carnelian_std::JsonToken<'_>) -> Result<Self, carnelian_std::FieldError> {";
    if class.is_shared {
        line(0, &format!("\nimpl carnelian_std::FromJson for {} {{", class.name));
        line(1, method);
        line(2, &format!("{}::from_json(input, start, token).map(Self::from)", class.data));
        line(1, "}");
        line(0, "}");
    }

    line(0, &format!("\nimpl carnelian_std::FromJson for {} {{", class.data));
    line(1, method);
    line(2, "if !matches!(token, carnelian_std::JsonToken::Object) {");
    line(3, "return Err(token.expected(start, \"object\"));");
    line(2, "}");

    for i in 0..fields.len() {
        line(2, &format!("let mut field_{i} = None;"));
    }
    line(2, "input.object(|_row, key| match key {");
    for (i, field) in fields.iter().enumerate() {
        line(3, &format!("{:?} => _row.field(&mut field_{i}),", field.name));
    }
    line(3, "_ => Ok(false),");
    line(2, "})?;");

    line(2, "Ok(Self::new(");
    for (i, field) in fields.iter().enumerate() {
        let name = &field.name;
        let expression = match &field.default {
            Some(expr) => format!("field_{i}.unwrap_or_else(|| {})", value(expr, 3)),
            None => format!("carnelian_std::JsonReader::required(field_{i}, start, {name:?})?"),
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
    let method = "fn to_json(&self, out: &mut carnelian_std::JsonWriter) {";
    if class.is_shared {
        line(0, &format!("\nimpl carnelian_std::ToJson for {} {{", class.name));
        line(1, method);
        line(2, "carnelian_std::ToJson::to_json(&self.0, out);");
        line(1, "}");
        line(0, "}");
    }

    line(0, &format!("\nimpl carnelian_std::ToJson for {} {{", class.data));
    line(1, method);
    line(2, "out.object(|_out| {");

    for field in &class.record.fields {
        line(3, &format!("_out.field({:?}, &self.{});", field.name, field.rust));
    }
    line(2, "});");
    line(1, "}");
    line(0, "}");
}

/// Constructs an object from the column positions selected for a result set.
fn read_row(out: &mut Rust, class: &Struct, format: &str, method: &str, module: &str) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    line(0, &format!("\nimpl carnelian_std::From{format} for {} {{", class.name));
    line(1, "const COLUMNS: &'static [(&'static str, bool)] = &[");
    for field in &class.record.fields {
        let required = field.default.is_none() && !field.optional;
        line(2, &format!("({:?}, {required}),", field.name));
    }
    line(1, "];");

    let prefix = if module.is_empty() { format } else { module };
    let root = format!("carnelian_std::{prefix}");
    line(1, &format!("fn from_{method}(row: &{root}Row<'_>) -> Result<Self, {root}Error> {{"));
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

    let source = if class.is_shared {
        line(2, "let data = self.0.borrow();");
        "data"
    } else {
        "self"
    };
    for field in &class.record.fields {
        line(2, &format!("out.field(&{source}.{});", field.rust));
    }
    line(1, "}");
    line(0, "}");
}
