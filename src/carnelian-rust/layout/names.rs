//! Rust identifiers for names kept by the checked program.

use crate::check;
use crate::homes::Home;
use crate::layout::types::{class_name, qualified};
use crate::layout::PARTS;
use crate::program::Program;
use crate::types::rust::{module_path, rust_ident, RustKind};
use crate::types::{short, ClassName, Type};

/// A function or local variable.
pub fn name(text: &str) -> String {
    rust_ident(text, RustKind::Function)
}

/// A function with the path of its file, such as `super::tools::twice`.
pub fn function_path(text: &str) -> String {
    match text.rsplit_once("::") {
        Some((file, last)) => format!("{}::{}", module_path(file), name(last)),
        None => name(text),
    }
}

/// The error for a text that cannot be read, of the file that something with this path is in.
pub fn parse_error_of(text: &str) -> String {
    let file = text.rsplit_once("::").map(|(file, _)| module_path(file));
    format!("{}::ParseError", file.as_deref().unwrap_or("crn"))
}

/// The name of a method in a Rust implementation.
pub fn method_name(text: &str) -> String {
    if text == check::INIT {
        "new".to_owned()
    } else {
        rust_ident(check::rust_name(text), RustKind::Method)
    }
}

/// The Rust name for a file or folder module segment.
pub fn module_name(text: &str) -> String {
    rust_ident(text, RustKind::Module)
}

/// The member used to access a field.
pub fn field_name(text: &str) -> String {
    rust_ident(text, RustKind::Field)
}

/// The variant of a multi-error result for an error type.
pub fn case_name(path: &str) -> String {
    variant_name(short(path))
}

/// The name of one variant declared in an enum.
pub fn variant_name(text: &str) -> String {
    rust_ident(text, RustKind::Variant)
}

/// The identifier of a constant.
pub fn const_name(text: &str) -> String {
    let name = rust_ident(short(text), RustKind::Const);
    match text.rsplit_once("::") {
        Some((path, _)) => format!("{}::{name}", module_path(path)),
        None => name,
    }
}

/// The type of something that may stand anywhere, for a function which only uses it while it runs.
pub fn anywhere(ty: &Type) -> String {
    format!("&dyn {PARTS}<{}>", super::rust(ty, Home::Own))
}

/// The data of a class, by its name in the defining file.
pub fn data_name(class: &ClassName) -> String {
    class_name(class, Home::Own)
}

/// The data of a class, by the name that a program has for it.
pub fn data_of(program: &Program, owner: &str) -> String {
    let mut all = program.classes.iter().chain(&program.others);
    let class = all.find(|one| one.name.path == owner);
    class.map_or_else(|| super::type_name(owner), |one| data_name(&one.name))
}

/// The handle to an object of exactly this class, where others are a kind of it.
pub fn exact_name(class: &ClassName) -> String {
    qualified(class, rust_ident(&format!("{}Self", short(class)), RustKind::Type))
}

/// The function that asks an object for a constant or a method of its class, by its name in Rust.
pub fn by_object(program: &Program, class: &str, name: &str) -> String {
    let mut all = program.classes.iter().chain(&program.others);
    let class = all.find(|one| one.name.path == class);
    let kind = class.map_or_else(|| super::type_name(name), |one| kind_name(&one.name));
    format!("{kind}::{name}")
}

/// The trait of every kind of a class.
pub fn kind_name(class: &ClassName) -> String {
    let name = short(class);
    let mark = if name.starts_with('_') { "_" } else { "" };
    let kind = format!("{mark}Any{}Kind", name.trim_start_matches('_'));
    qualified(class, rust_ident(&kind, RustKind::Type))
}

/// A handle to a class instance, or the error itself.
pub fn handle_name(class: &ClassName) -> String {
    class_name(class, Home::Shared)
}

/// The type whose name stands before a constant or a method of a class or an enum.
pub fn owner_name(program: &Program, owner: &str) -> String {
    let mut all = program.classes.iter().chain(&program.others);
    let class = all.find(|one| one.name.path == owner);
    class.map_or_else(|| super::type_name(owner), |one| handle_name(&one.name))
}
