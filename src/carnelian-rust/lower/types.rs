//! Types.

use crate::types::Type;

/// The Rust type of a value somebody owns.
pub fn owned(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".to_owned(),
        Type::None => "()".to_owned(),
        Type::Broken => unreachable!("a program with a mistake is not lowered"),
    }
}
