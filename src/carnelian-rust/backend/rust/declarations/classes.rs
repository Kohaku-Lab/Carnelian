//! Classes and errors.

use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::text::Rust;
use crate::lower::forms::Struct;

/// Writes a struct and its `new`.
pub fn class(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let names: Vec<&str> = one.fields.iter().map(|field| field.name.as_str()).collect();
    let params: Vec<String> =
        one.fields.iter().map(|field| format!("{}: {}", field.name, field.ty)).collect();

    // What it holds.
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    out.line(0, &format!("#[derive({})]", one.can.join(", ")), origin);
    out.line(0, &format!("{}struct {}{args} {{", public(one.public), one.name), origin);
    for (field, param) in one.fields.iter().zip(&params) {
        out.line(1, &format!("{}{param},", public(field.public)), Some(field.span));
    }
    out.line(0, "}\n", origin);

    // How it is made.
    let mut line = |deep: usize, text: &str| out.line(deep, text, origin);
    line(0, &format!("impl{generics} {}{args} {{", one.name));
    if one.maker.is_none() {
        line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")));
        line(2, &format!("Self {{ {} }}", names.join(", ")).replace("{  }", "{}"));
        line(1, "}");
    }

    if let Some(maker) = &one.maker {
        function(out, 1, maker);
    }
    for method in &one.methods {
        out.line(0, "", None);
        function(out, 1, method);
    }
    out.line(0, "}", origin);
}

/// Writes how an object is written as text, which is how the program makes it.
pub fn shown(out: &mut Rust, one: &Struct) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));

    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    let generics = generics.replace(": Clone", ": Clone + crn::Repr");
    line(0, &format!("\nimpl{generics} crn::Repr for {}{args} {{", one.name));
    line(1, "fn write(&self, out: &mut String) {");
    if one.abilities.says_repr {
        line(2, "*out += &self.repr();");
        line(1, "}");
        return line(0, "}");
    }
    line(2, &format!("*out += \"{}(\";", one.written));

    for (at, field) in one.fields.iter().enumerate() {
        let before = if at > 0 { ", " } else { "" };
        let name = field.name.trim_start_matches("r#");
        line(2, &format!("*out += \"{before}{name}=\";"));
        line(2, &format!("crn::Repr::write(&self.{}, out);", field.name));
    }

    line(2, "*out += \")\";");
    line(1, "}");
    line(0, "}");
}

/// Writes the methods of an error, which has other ones beside them.
pub fn error_methods(out: &mut Rust, one: &Struct) {
    if one.methods.is_empty() {
        return;
    }

    out.line(0, &format!("\nimpl {} {{", one.name), Some(one.span));
    methods(out, &one.methods);
    out.line(0, "}", Some(one.span));
}
