//! What stands at the left edge of a file.

use crate::syntax::tree::{Class, Function, Item, Mode, Module, Param, TypeName};
use crate::syntax::writer::statements::block;
use crate::syntax::writer::values::value;

/// The text of a file.
pub fn write(module: &Module) -> String {
    let items: Vec<String> = module.items.iter().map(item).collect();
    items.join("\n\n")
}

/// A declaration, with a line end behind its last line.
fn item(one: &Item) -> String {
    let marks: String = one.marks().iter().map(|mark| format!("@{}\n", mark.text)).collect();

    let text = match one {
        Item::Class(one) => class(one),
        Item::Function(one) => function(one, 0),
    };
    marks + &text
}

/// A class with its fields and methods.
fn class(one: &Class) -> String {
    let base = match &one.base {
        Some(base) => format!("({})", base.text),
        None => String::new(),
    };

    let fields: String = one.fields.iter().map(|field| format!("    {}\n", param(field))).collect();
    let methods: Vec<String> = one.methods.iter().map(|method| function(method, 1)).collect();
    let parts = [fields, methods.join("\n")];
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();

    let body = if parts.is_empty() { "    pass\n".to_owned() } else { parts.join("\n") };
    format!("class {}{base}:\n{body}", one.name.text)
}

/// A function with its body, `deep` steps from the left edge.
fn function(one: &Function, deep: usize) -> String {
    let name = &one.name.text;
    let receiver = one.receiver.iter().map(|receiver| format!("{}self", mode(receiver.mode)));
    let params: Vec<String> = receiver.chain(one.params.iter().map(param)).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {}", type_name(ty)),
        None => String::new(),
    };

    let errors: Vec<&str> = one.raises.iter().map(|error| error.text.as_str()).collect();
    let raises = match errors.is_empty() {
        true => String::new(),
        false => format!(" raises {}", errors.join(", ")),
    };

    let (space, params) = ("    ".repeat(deep), params.join(", "));
    format!("{space}def {name}({params}){gives}{raises}:\n{}", block(&one.body, deep + 1))
}

/// The word before a parameter, with the space behind it.
fn mode(mode: Mode) -> &'static str {
    match mode {
        Mode::Read => "",
        Mode::Mutable => "mutable ",
        Mode::Take => "take ",
    }
}

/// `name: type = default`, with the word before it.
pub fn param(one: &Param) -> String {
    let default = match &one.default {
        Some(default) => format!(" = {}", value(default, 0)),
        None => String::new(),
    };

    format!("{}{}: {}{default}", mode(one.mode), one.name.text, type_name(&one.ty))
}

/// A type with the types in its brackets.
pub fn type_name(one: &TypeName) -> String {
    let args: Vec<String> = one.args.iter().map(type_name).collect();

    match args.is_empty() {
        true => one.name.text.clone(),
        false => format!("{}[{}]", one.name.text, args.join(", ")),
    }
}
