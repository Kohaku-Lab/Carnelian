//! Types.

use crate::lower::names::type_name;
use crate::types::Type;

/// The Rust type of a value somebody owns.
pub fn owned(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".to_owned(),
        Type::Float => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Str => "String".to_owned(),
        Type::List(item) => format!("Vec<{}>", owned(item)),
        Type::Class(name) => type_name(name),
        Type::None => "()".to_owned(),
        Type::Broken => unreachable!("a program with a mistake is not lowered"),
    }
}

/// The Rust type of a parameter that is only read.
pub fn read(ty: &Type) -> String {
    match ty {
        Type::Str => "&str".to_owned(),
        Type::List(item) => format!("&[{}]", owned(item)),
        Type::Class(name) => format!("&{}", type_name(name)),
        _ => owned(ty),
    }
}
