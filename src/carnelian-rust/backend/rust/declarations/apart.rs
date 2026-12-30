//! Copies of objects that have nothing in common with them.

use crate::backend::rust::text::Rust;
use crate::lower::forms::{Enum, Struct};

/// Writes how an object is copied with everything in it.
pub fn of_class(out: &mut Rust, one: &Struct, fields: &[&str]) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    let (name, args) = (&one.name, &one.abilities.args);
    let generics = one.abilities.generics.replace(": Clone", ": Clone + crn::Apart");

    line(0, &format!("\nimpl{generics} crn::Apart for {name}{args} {{"));
    line(1, "fn apart(&self) -> Self {");
    if one.is_error {
        line(2, "self.clone()");
        line(1, "}");
        return line(0, "}");
    }

    let of = if one.is_shared { "one" } else { "self" };
    if one.is_shared {
        line(2, "let one = self.borrow();");
    }
    let fields = fields.iter().map(|field| format!("{field}: crn::apart(&{of}.{field})"));
    let fields = fields.collect::<Vec<_>>().join(", ");
    line(2, &super::classes::made(one, &fields));
    line(1, "}");
    line(0, "}");
}

/// Writes how one of an enum is copied with everything in it.
pub fn of_enum(out: &mut Rust, one: &Enum) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl crn::Apart for {} {{", one.name));
    line(1, "fn apart(&self) -> Self {");
    line(2, "match self {");

    for variant in &one.variants {
        let names: Vec<&str> = variant.fields.iter().map(|field| field.name.as_str()).collect();
        let copies: Vec<String> =
            names.iter().map(|name| format!("{name}: crn::apart({name})")).collect();
        let name = &variant.name;

        match names.is_empty() {
            true => line(3, &format!("Self::{name} => Self::{name},")),
            false => {
                let (names, copies) = (names.join(", "), copies.join(", "));
                line(3, &format!("Self::{name} {{ {names} }} => Self::{name} {{ {copies} }},"));
            }
        }
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}
