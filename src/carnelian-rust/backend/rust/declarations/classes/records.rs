//! The Rust implementations for reading and writing public fields of a class.

use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::Struct;

/// Writes just the directions a program uses.
pub fn records(out: &mut Rust, class: &Struct) {
    if class.record.read {
        read(out, class);
    }
    if class.record.write {
        write(out, class);
    }
}

/// Matches input keys by name and constructs the object in declaration order.
fn read(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    let fields = &class.record.fields;
    line(0, &format!("\nimpl carnelian_std::FromJson for {} {{", class.name));
    line(1, "fn from_json(input: &mut carnelian_std::JsonReader<'_>, start: usize, token: carnelian_std::JsonToken<'_>) -> Result<Self, carnelian_std::FieldError> {");
    line(2, "if !matches!(token, carnelian_std::JsonToken::Object) {");
    line(3, "return Err(token.expected(start, \"object\"));");
    line(2, "}");

    for (name, _, _) in fields {
        line(2, &format!("let mut field_{name} = None;"));
    }
    line(2, "input.object(|row, key| match key {");
    for (name, _, _) in fields {
        line(3, &format!("{name:?} => row.field(&mut field_{name}),"));
    }
    line(3, "_ => Ok(false),");
    line(2, "})?;");

    line(2, "Ok(Self::new(");
    for (name, _, default) in fields {
        let expression = match default {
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
fn write(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    line(0, &format!("\nimpl carnelian_std::ToJson for {} {{", class.name));
    line(1, "fn to_json(&self, out: &mut carnelian_std::JsonWriter) {");
    line(2, "out.object(|out| {");

    for (name, rust, _) in &class.record.fields {
        line(3, &format!("out.field({name:?}, &self.{rust});"));
    }
    line(2, "});");
    line(1, "}");
    line(0, "}");
}
