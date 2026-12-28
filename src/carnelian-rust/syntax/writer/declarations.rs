//! What stands at the left edge of a file.

use crate::syntax::tree::{Class, Function, Item, Module, Param, TypeName};
use crate::syntax::writer::statements::block;
use crate::syntax::writer::values::value;

/// The text of a file.
pub fn write(module: &Module) -> String {
    let items: Vec<String> = module.items.iter().map(item).collect();
    items.join("\n\n")
}

/// A declaration, with a line end behind its last line.
fn item(one: &Item) -> String {
    match one {
        Item::Class(one) => class(one),
        Item::Function(one) => function(one),
    }
}

/// A class with its fields.
fn class(one: &Class) -> String {
    let fields: String = match one.fields.is_empty() {
        true => "    pass\n".to_owned(),
        false => one.fields.iter().map(|field| format!("    {}\n", param(field))).collect(),
    };

    let base = match &one.base {
        Some(base) => format!("({})", base.text),
        None => String::new(),
    };

    format!("class {}{base}:\n{fields}", one.name.text)
}

/// A function with its body.
fn function(one: &Function) -> String {
    let name = &one.name.text;
    let params: Vec<String> = one.params.iter().map(param).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {}", type_name(ty)),
        None => String::new(),
    };

    let errors: Vec<&str> = one.raises.iter().map(|error| error.text.as_str()).collect();
    let raises = match errors.is_empty() {
        true => String::new(),
        false => format!(" raises {}", errors.join(", ")),
    };

    format!("def {name}({}){gives}{raises}:\n{}", params.join(", "), block(&one.body, 1))
}

/// `name: type = default`.
pub fn param(one: &Param) -> String {
    let default = match &one.default {
        Some(default) => format!(" = {}", value(default, 0)),
        None => String::new(),
    };

    format!("{}: {}{default}", one.name.text, type_name(&one.ty))
}

/// A type with the types in its brackets.
pub fn type_name(one: &TypeName) -> String {
    let args: Vec<String> = one.args.iter().map(type_name).collect();

    match args.is_empty() {
        true => one.name.text.clone(),
        false => format!("{}[{}]", one.name.text, args.join(", ")),
    }
}
