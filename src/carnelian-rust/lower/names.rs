//! Names of a program that mean something else in Rust.

use crate::check::rust_name;
pub use crate::types::rust::{
    choose, copy_name, has_upper, is_lower_type, module_path, rust_ident, RustKind,
};

/// The Rust name for the class, enum, trait, or type parameter `text`.
pub fn type_name(text: &str) -> String {
    path(text, |text| rust_ident(text, RustKind::Type))
}

/// The Rust name for the variant `text`, which always stands behind its enum.
pub fn variant_name(text: &str) -> String {
    rust_ident(text, RustKind::Variant)
}

/// The Rust name for something that may be in another file: `last` says how the last part is called.
pub fn path(text: &str, last: impl Fn(&str) -> String) -> String {
    match text.rsplit_once("::") {
        Some((before, text)) => format!("{}::{}", module_path(before), last(text)),
        None => last(text),
    }
}

/// A function or constructor, with the type arguments on the name they belong to.
pub fn function_name(function: &str, types: &str) -> String {
    match function.strip_suffix("::new") {
        Some(class) => format!("{}{types}::new", type_name(class)),
        None => format!("{}{types}", path(function, name)),
    }
}

/// The Rust name for the method `text`.
pub fn method_name(text: &str) -> String {
    let special = rust_name(text);
    if special != text {
        special.to_owned()
    } else {
        rust_ident(text, RustKind::Method)
    }
}

/// The Rust name for a field of a class or an error.
pub fn field_name(text: &str, is_error: bool) -> String {
    if is_error && text == "cause" {
        "cause_".to_owned()
    } else {
        rust_ident(text, RustKind::Field)
    }
}

/// The Rust name for a variable. What the compiler named itself has a dot in its name.
pub fn own_name(text: &str) -> String {
    name(text.rsplit_once('.').map_or(text, |(_, last)| last))
}

/// The Rust name for a constant, which has capital letters there.
pub fn const_name(text: &str) -> String {
    rust_ident(text, RustKind::Const)
}

/// The Rust name for a file or folder module segment.
pub fn module_name(text: &str) -> String {
    rust_ident(text, RustKind::Module)
}

/// The Rust name for `text`.
pub fn name(text: &str) -> String {
    rust_ident(text, RustKind::Local)
}
