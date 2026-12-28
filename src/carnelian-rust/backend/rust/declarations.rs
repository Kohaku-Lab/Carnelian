//! A file, its types and its functions.

use crate::backend::rust::errors::{error, error_set};
use crate::backend::rust::helpers;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::lower::forms::{Function, Module, Struct};
use crate::source::SourceFile;

/// The text of a Rust file that comes from `file`.
pub fn print(module: &Module, file: &SourceFile) -> Rust {
    let mut out = Rust::default();

    let name = &file.name;
    out.line(
        0,
        &format!("// Made by Carnelian from {name}. Change that file, not this one."),
        None,
    );

    for shown in &module.shows {
        out.line(0, &format!("\npub use crn::{shown};"), None);
    }
    for one in &module.structs {
        out.line(0, "", None);
        match one.is_error {
            true => error(&mut out, one),
            false => class(&mut out, one),
        }
    }

    for one in &module.error_sets {
        out.line(0, "", None);
        error_set(&mut out, one);
    }
    for one in &module.functions {
        out.line(0, "", None);
        function(&mut out, one);
    }

    helpers::write(&mut out, &module.helpers, name);
    out
}

/// Writes a struct and its `new`.
fn class(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let mut line = |deep: usize, text: &str| out.line(deep, text, origin);
    let names: Vec<&str> = one.fields.iter().map(|field| field.name.as_str()).collect();
    let params: Vec<String> =
        one.fields.iter().map(|field| format!("{}: {}", field.name, field.ty)).collect();

    // What it holds.
    line(0, "#[derive(Clone, Debug, PartialEq)]");
    line(0, &format!("{}struct {} {{", public(one.public), one.name));
    for (field, param) in one.fields.iter().zip(&params) {
        line(1, &format!("{}{param},", public(field.public)));
    }
    line(0, "}\n");

    // How it is made.
    line(0, &format!("impl {} {{", one.name));
    line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")));
    line(2, &format!("Self {{ {} }}", names.join(", ")).replace("{  }", "{}"));
    line(1, "}");
    line(0, "}");
}

/// Writes a function.
fn function(out: &mut Rust, one: &Function) {
    let origin = Some(one.span);
    let head = head(one);

    if one.body.is_empty() {
        return out.line(0, &format!("{head} {{}}"), origin);
    }

    out.line(0, &format!("{head} {{"), origin);
    block(out, 1, &one.body);
    out.line(0, "}", origin);
}

/// The first line of a function, up to its brace.
fn head(one: &Function) -> String {
    let params: Vec<String> =
        one.params.iter().map(|param| format!("{}: {}", param.name, param.ty)).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {ty}"),
        None => String::new(),
    };

    format!("{}fn {}({}){gives}", public(one.public), one.name, params.join(", "))
}

/// The word before something that other modules may use.
pub fn public(is_public: bool) -> &'static str {
    if is_public {
        "pub "
    } else {
        ""
    }
}
