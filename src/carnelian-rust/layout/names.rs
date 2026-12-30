//! Rust identifiers for names kept by the checked program.

use crate::check;
use crate::homes::Home;
use crate::layout::types::class_name;
use crate::types::rust::{rust_ident, RustKind};
use crate::types::{short, ClassName};

/// A function or local variable.
pub fn name(text: &str) -> String {
    rust_ident(text, RustKind::Function)
}

/// The name of a method in a Rust implementation.
pub fn method_name(text: &str) -> String {
    if text == check::INIT {
        "new".to_owned()
    } else {
        rust_ident(check::rust_name(text), RustKind::Method)
    }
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
    rust_ident(text, RustKind::Const)
}

/// The data of a class, by its name in the defining file.
pub fn data_name(class: &ClassName) -> String {
    class_name(class, Home::Own)
}

/// A handle to a class instance, or the error itself.
pub fn handle_name(class: &ClassName) -> String {
    class_name(class, Home::Shared)
}
