//! Names that may have a path before them.

use std::fmt;

use crate::stdlib::ROOT;
use crate::types::Type;

/// Whether the name belongs to another Carnelian file.
pub fn in_file(name: &str) -> bool {
    matches!(name.split_once("::"), Some(("super" | ROOT, _)))
}

/// The name of something without the path that leads to it.
pub fn short(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The end of a type that can fail: ` raise A, B`, or nothing.
pub(super) fn raising(raises: &[String]) -> String {
    let names: Vec<_> = raises.iter().map(|name| short(name)).collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(" raise {}", names.join(", "))
    }
}

/// The name of something as a message says it: what is in another file has its own name, and what is in
/// a crate has the path to it.
pub fn said(name: &str) -> &str {
    if in_file(name) || crate::types::builtins::family(name).is_some() {
        short(name)
    } else {
        name
    }
}

impl fmt::Display for Type {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => out.write_str("int"),
            Type::BigInt => out.write_str("bigint"),
            Type::Float => out.write_str("float"),
            Type::Bool => out.write_str("bool"),
            Type::Str => out.write_str("str"),

            Type::Bytes => out.write_str("bytes"),
            Type::Sized(size) => out.write_str(size.name()),

            Type::List(item) => write!(out, "list[{item}]"),
            Type::Set(item) => write!(out, "set[{item}]"),
            Type::Tuple(parts) => {
                let parts: Vec<String> = parts.iter().map(Type::to_string).collect();
                write!(out, "tuple[{}]", parts.join(", "))
            }
            Type::Dict(key, value) => write!(out, "dict[{key}, {value}]"),
            Type::Class(name, args) if args.is_empty() => out.write_str(short(name)),
            Type::Class(name, args) => {
                let args: Vec<String> = args.iter().map(Type::to_string).collect();
                write!(out, "{}[{}]", short(name), args.join(", "))
            }

            Type::Param(one) => out.write_str(&one.name),
            Type::Any(name) => write!(out, "any {}", short(name)),
            Type::Function(one) => write!(out, "{one}"),
            Type::Iterator(one) => {
                write!(out, "Iterator[{}]{}", one.gives, raising(&one.raises))
            }

            Type::Enum(one) if !one.members.is_empty() => {
                let names: Vec<_> = one.members.iter().map(Type::to_string).collect();
                out.write_str(&names.join(" | "))
            }
            Type::Enum(one) => out.write_str(short(&one.name)),
            Type::Distinct(name, _) => out.write_str(short(name)),
            Type::Rust(one) => write!(out, "{one}"),
            Type::Maybe(inner) => write!(out, "{inner} | None"),
            Type::Own(inner) => write!(out, "own {inner}"),

            Type::None => out.write_str("None"),
            Type::Broken => out.write_str("?"),
        }
    }
}
