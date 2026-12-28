//! What stands at the left edge of a file.

use crate::syntax::tree::{Function, Module, Param};
use crate::syntax::writer::statements::block;

/// The text of a file.
pub fn write(module: &Module) -> String {
    let functions: Vec<String> = module.functions.iter().map(function).collect();
    functions.join("\n\n")
}

/// A function, with a line end behind its last line.
fn function(one: &Function) -> String {
    let name = &one.name.text;
    let params: Vec<String> = one.params.iter().map(param).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {}", ty.name.text),
        None => String::new(),
    };

    format!("def {name}({}){gives}:\n{}", params.join(", "), block(&one.body, 1))
}

/// `name: type`.
fn param(one: &Param) -> String {
    format!("{}: {}", one.name.text, one.ty.name.text)
}
