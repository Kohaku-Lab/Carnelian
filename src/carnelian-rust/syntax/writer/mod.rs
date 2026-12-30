//! The syntax tree as text again, in the one form the language has for it.

mod cases;
mod declarations;
mod statements;
mod values;

pub use declarations::{head as write_head, param as write_param, type_name as write_type, write};

pub(crate) use values::pattern as write_pattern;

use crate::syntax::tree::Expr;

/// The text of a value that stands alone.
pub fn write_value(value: &Expr) -> String {
    values::value(value, 0)
}
