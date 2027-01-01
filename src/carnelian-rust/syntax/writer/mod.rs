//! The syntax tree as text again, in the one form the language has for it.

mod cases;
mod declarations;
mod statements;
mod values;

pub use declarations::{head as write_head, param as write_param, type_name as write_type, write};

/// Preserve which of the two ways of giving nothing the author chose.
fn result(ty: Option<&crate::syntax::tree::TypeName>, says_none: bool) -> String {
    match ty {
        Some(ty) => format!(" -> {}", write_type(ty)),
        None if says_none => " -> None".into(),
        None => String::new(),
    }
}

/// Write the permission next to its callback argument, including inside a nested type.
fn type_arguments(one: &crate::syntax::tree::TypeName, sep: &str) -> String {
    let args = one.args.iter().enumerate().map(|(at, part)| {
        let mut text = write_type(part);
        if let crate::syntax::tree::TypeForm::Function { mutable, .. } = &one.form {
            if mutable[at] {
                text.insert_str(0, "mutable ");
            }
        }
        text
    });
    args.collect::<Vec<_>>().join(sep)
}

pub(crate) use values::pattern as write_pattern;

use crate::syntax::tree::Expr;

/// The text of a value that stands alone.
pub fn write_value(value: &Expr) -> String {
    values::value(value, 0)
}
