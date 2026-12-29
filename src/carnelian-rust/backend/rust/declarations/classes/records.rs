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

/// Reads the fields in constructor order with defaults for absent fields.
fn read(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    let fields = &class.record.fields;
    let names: Vec<_> = fields.iter().map(|(field, _, _)| field).collect();
    line(0, &format!("\nimpl carnelian_std::FromRow for {} {{", class.name));
    line(1, "fn from_row(value: &carnelian_std::Record, allow_extra: bool) -> Result<Self, carnelian_std::FieldError> {");
    let row = if fields.is_empty() { "_" } else { "row" };
    line(2, &format!("let {row} = value.row(&{names:?}, allow_extra)?;"));

    line(2, "Ok(Self::new(");
    for (field, _, default) in fields {
        match default {
            Some(expr) => line(3, &format!("row.get_or({field:?}, || {})?,", value(expr, 3))),
            None => line(3, &format!("row.get({field:?})?,")),
        }
    }
    line(2, "))");
    line(1, "}");
    line(0, "}");
}

/// Writes public fields in declaration order under their Carnelian names.
fn write(out: &mut Rust, class: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(class.span));
    line(0, &format!("\nimpl carnelian_std::ToRow for {} {{", class.name));
    line(1, "fn to_row(&self) -> carnelian_std::Record {");
    line(2, "carnelian_std::Record::Object(carnelian_std::Dict::from([");

    for (name, rust, _) in &class.record.fields {
        line(3, &format!("({name:?}.to_owned(), carnelian_std::ToRow::to_row(&self.{rust})),"));
    }
    line(2, "]))");
    line(1, "}");
    line(0, "}");
}
