//! Text fields for standard values and enum variants without data.

use crate::backend::rust::text::Rust;
use crate::form::rust::{Enum, Record, Variant};
use crate::source::Span;

/// Reads and writes a variant under its name in the source.
pub fn enum_fields(out: &mut Rust, one: &Enum) {
    let record = &one.record;
    if record.from_json
        || record.to_json
        || record.from_csv
        || record.to_csv
        || record.from_sqlite
        || record.to_sqlite
    {
        scalar(out, &one.name, &one.name, record, &one.variants, one.span);
    }
}

/// Emits the conversions used for a scalar in a record.
pub(super) fn scalar(
    out: &mut Rust,
    name: &str,
    written: &str,
    record: &Record,
    variants: &[Variant],
    span: Span,
) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(span));
    let expected = if variants.is_empty() {
        written.to_owned()
    } else {
        variants.iter().map(|v| v.written.as_str()).collect::<Vec<_>>().join(" or ")
    };

    if record.from_sqlite || record.to_sqlite {
        sqlite(&mut line, name, record, variants, &expected);
    }

    if record.from_json {
        line(0, &format!("\nimpl carnelian_std::FromJson for {name} {{"));
        line(1, "fn from_json(_: &mut carnelian_std::JsonReader<'_>, at: usize, token: carnelian_std::JsonToken<'_>) -> Result<Self, carnelian_std::FieldError> {");
        line(2, "use carnelian_std::JsonToken;");
        line(2, "let text = match &token {");
        line(3, "JsonToken::Text(s) => s.as_ref(),");
        if record.parser == Some("parse_decimal") {
            line(3, "JsonToken::Int(n) | JsonToken::Float(n) => *n,");
        }
        line(3, &format!("_ => return Err(token.expected(at, {expected:?})),"));
        line(2, "};");
        let error = format!("token.expected(at, {expected:?})");
        parse(&mut line, record, variants, &error);
    }

    if record.from_csv {
        line(0, &format!("\nimpl carnelian_std::FromCell for {name} {{"));
        line(
            1,
            "fn parse(value: std::borrow::Cow<'_, str>, _: bool) -> Result<Self, &'static str> {",
        );
        line(2, "let text = value.as_ref();");
        parse(&mut line, record, variants, &format!("{expected:?}"));
    }

    if record.to_json {
        line(0, &format!("\nimpl carnelian_std::ToJson for {name} {{"));
        line(1, "fn to_json(&self, out: &mut carnelian_std::JsonWriter) {");
        write(&mut line, record, variants, "out.quoted");
    }
    if record.to_csv {
        line(0, &format!("\nimpl carnelian_std::ToCell for {name} {{"));
        line(1, "fn write(&self, out: &mut carnelian_std::CsvWriter) {");
        write(&mut line, record, variants, "out.field_text");
    }
}

/// Reads or binds a library scalar or an enum by its exact text.
fn sqlite(
    line: &mut impl FnMut(usize, &str),
    name: &str,
    record: &Record,
    variants: &[Variant],
    expected: &str,
) {
    if record.from_sqlite {
        line(0, &format!("\nimpl carnelian_std::sqlite::Field for {name} {{"));
        line(
            1,
            "fn read(value: carnelian_std::sqlite::ValueRef<'_>) -> Result<Self, &'static str> {",
        );

        if record.parser == Some("parse_decimal") {
            line(2, "if let carnelian_std::sqlite::ValueRef::Integer(n) = value {");
            line(3, "return parse_decimal(&n.to_string()).map_err(|_| \"Decimal\");");
            line(2, "}");
        }
        line(2, &format!("let text = value.as_str().map_err(|_| {expected:?})?;"));
        parse(line, record, variants, &format!("{expected:?}"));
    }

    if record.to_sqlite {
        line(0, &format!("\nimpl carnelian_std::sqlite::SqlValue for {name} {{"));
        line(1, "fn bind(&self) -> carnelian_std::sqlite::Value {");

        if record.parser.is_some() {
            let expr = as_text(record);
            line(2, &format!("carnelian_std::sqlite::Value::Text({expr})"));
        } else {
            line(2, "carnelian_std::sqlite::Value::Text(match self {");
            for v in variants {
                line(3, &format!("Self::{} => {:?}.to_owned(),", v.name, v.written));
            }
            line(2, "})");
        }

        line(1, "}");
        line(0, "}");
    }
}

/// The canonical text of a standard library value.
fn as_text(record: &Record) -> &'static str {
    match record.parser {
        Some("parse_date") => "self.isoformat()",
        Some("parse_datetime") => "self.isoformat(\"T\")",
        _ => "self.to_string()",
    }
}

/// Converts one field using a standard parser or an exact match on the variant name.
fn parse(line: &mut impl FnMut(usize, &str), record: &Record, variants: &[Variant], error: &str) {
    if let Some(parser) = record.parser {
        line(2, &format!("{parser}(text).map_err(|_| {error})"));
    } else {
        line(2, "match text {");
        for v in variants {
            line(3, &format!("{:?} => Ok(Self::{}),", v.written, v.name));
        }
        line(3, &format!("_ => Err({error}),"));
        line(2, "}");
    }
    line(1, "}");
    line(0, "}");
}

/// Appends formatted text to the output without adding another field separator.
fn write(line: &mut impl FnMut(usize, &str), record: &Record, variants: &[Variant], method: &str) {
    if record.parser.is_some() {
        let value = as_text(record);
        line(2, &format!("{method}(&{value});"));
    } else {
        line(2, &format!("{method}(match self {{"));

        for v in variants {
            line(3, &format!("Self::{} => {:?},", v.name, v.written));
        }
        line(2, "});");
    }

    line(1, "}");
    line(0, "}");
}
