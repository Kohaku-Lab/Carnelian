//! Types.

use crate::lower::names::type_name;
use crate::program::Mode;
use crate::types::Type;

/// The Rust type of a value somebody owns.
pub fn owned(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".to_owned(),
        Type::Float => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Str => "String".to_owned(),
        Type::Bytes => "Vec<u8>".to_owned(),
        Type::Sized(size) => size.name().to_owned(),

        Type::List(item) => format!("Vec<{}>", owned(item)),
        Type::Set(item) => format!("indexmap::IndexSet<{}>", owned(item)),
        Type::Tuple(parts) => match parts.as_slice() {
            [only] => format!("({},)", owned(only)),
            parts => format!("({})", parts.iter().map(owned).collect::<Vec<_>>().join(", ")),
        },

        Type::Dict(key, value) => {
            format!("indexmap::IndexMap<{}, {}>", owned(key), owned(value))
        }

        Type::Class(name) => type_name(name),
        Type::Enum(one) => type_name(&one.name),
        Type::Rust(one) => one.path.clone(),
        Type::Maybe(inner) => format!("Option<{}>", owned(inner)),
        Type::None => "()".to_owned(),
        Type::Broken => unreachable!("a program with a mistake is not lowered"),
    }
}

/// The Rust type of a parameter that is only read.
pub fn read(ty: &Type) -> String {
    match ty {
        Type::Str => "&str".to_owned(),
        Type::Bytes => "&[u8]".to_owned(),
        Type::Maybe(inner) if !inner.is_plain() => format!("Option<{}>", read(inner)),
        Type::List(item) => format!("&[{}]", owned(item)),
        Type::Rust(one) => format!("&{}", one.path),
        ty if !ty.is_plain() => format!("&{}", owned(ty)),
        _ => owned(ty),
    }
}

/// The Rust type of a parameter.
pub fn param(ty: &Type, mode: Mode) -> String {
    match mode {
        Mode::Read => read(ty),
        Mode::Mutable => format!("&mut {}", owned(ty)),
        Mode::Take => owned(ty),
    }
}
