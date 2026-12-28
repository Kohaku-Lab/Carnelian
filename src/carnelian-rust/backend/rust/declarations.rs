//! A file and its functions.

use crate::backend::rust::helpers::helpers;
use crate::backend::rust::statements::statement;
use crate::backend::rust::text::Rust;
use crate::lower::forms::{Function, Module};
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

    for one in &module.functions {
        out.line(0, "", None);
        function(&mut out, one);
    }

    helpers(&mut out, &module.helpers, name);
    out
}

/// Writes a function.
fn function(out: &mut Rust, one: &Function) {
    let origin = Some(one.span);
    let head = head(one);

    if one.body.is_empty() {
        return out.line(0, &format!("{head} {{}}"), origin);
    }

    out.line(0, &format!("{head} {{"), origin);
    for line in &one.body {
        out.line(1, &statement(line), Some(line.span));
    }
    out.line(0, "}", origin);
}

/// The first line of a function, up to its brace.
fn head(one: &Function) -> String {
    let public = if one.public { "pub " } else { "" };
    let params: Vec<String> =
        one.params.iter().map(|param| format!("{}: {}", param.name, param.ty)).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {ty}"),
        None => String::new(),
    };

    format!("{public}fn {}({}){gives}", one.name, params.join(", "))
}
