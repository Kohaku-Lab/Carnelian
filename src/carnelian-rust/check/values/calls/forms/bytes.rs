//! Forms of `bytes` methods.

use crate::types::builtins::Method;
use crate::types::Type;

/// The form of a method of bytes.
pub(super) fn of_bytes(method: Method, count: usize) -> (Vec<Type>, Type, &'static str) {
    let chunks = Type::List(Box::new(Type::Bytes));
    let parts = Type::Tuple(vec![Type::Bytes, Type::Bytes, Type::Bytes]);

    match method {
        Method::Decode => (vec![], Type::Str, "data.decode()"),
        Method::Hex => (vec![], Type::Str, "data.hex()"),
        Method::StartsWith => (vec![Type::Bytes], Type::Bool, "data.startswith(start)"),
        Method::EndsWith => (vec![Type::Bytes], Type::Bool, "data.endswith(end)"),
        Method::RemovePrefix => (vec![Type::Bytes], Type::Bytes, "data.removeprefix(prefix)"),
        Method::RemoveSuffix => (vec![Type::Bytes], Type::Bytes, "data.removesuffix(suffix)"),

        Method::Find => of_bytes_search("data.find", count),
        Method::Rfind => of_bytes_search("data.rfind", count),
        Method::Index => of_bytes_search("data.index", count),
        Method::Rindex => of_bytes_search("data.rindex", count),
        Method::Count => of_bytes_search("data.count", count),

        Method::Split if count == 0 => (vec![], chunks, "data.split()"),
        Method::Split if count == 1 => (vec![Type::Bytes.or_none()], chunks, "data.split(sep)"),
        Method::Split => {
            (vec![Type::Bytes.or_none(), Type::Int], chunks, "data.split(sep, maxsplit)")
        }
        Method::SplitLines if count == 0 => (vec![], chunks, "data.splitlines()"),
        Method::SplitLines => (vec![Type::Bool], chunks, "data.splitlines(keepends)"),

        Method::Join => (vec![chunks], Type::Bytes, "between.join(parts)"),
        Method::Replace => (vec![Type::Bytes, Type::Bytes], Type::Bytes, "data.replace(old, new)"),
        Method::Partition => (vec![Type::Bytes], parts, "data.partition(sep)"),
        Method::Upper => (vec![], Type::Bytes, "data.upper()"),
        Method::Lower => (vec![], Type::Bytes, "data.lower()"),
        Method::IsDigit => (vec![], Type::Bool, "data.isdigit()"),
        Method::IsSpace => (vec![], Type::Bool, "data.isspace()"),

        Method::Lstrip if count == 0 => (vec![], Type::Bytes, "data.lstrip()"),
        Method::Lstrip => (vec![Type::Bytes], Type::Bytes, "data.lstrip(chars)"),
        Method::Rstrip if count == 0 => (vec![], Type::Bytes, "data.rstrip()"),
        Method::Rstrip => (vec![Type::Bytes], Type::Bytes, "data.rstrip(chars)"),
        Method::Strip if count == 0 => (vec![], Type::Bytes, "data.strip()"),
        _ => (vec![Type::Bytes], Type::Bytes, "data.strip(chars)"),
    }
}

/// The form of `find`, `rfind`, `index`, `rindex`, or `count` on bytes with 1, 2, or 3 arguments.
fn of_bytes_search(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    let takes = match count {
        1 => vec![Type::Bytes],
        2 => vec![Type::Bytes, Type::Int],
        _ => vec![Type::Bytes, Type::Int, Type::Int],
    };

    let written = match (name, count) {
        ("data.find", 1) => "data.find(sub)",
        ("data.find", 2) => "data.find(sub, start)",
        ("data.find", _) => "data.find(sub, start, end)",
        ("data.rfind", 1) => "data.rfind(sub)",
        ("data.rfind", 2) => "data.rfind(sub, start)",
        ("data.rfind", _) => "data.rfind(sub, start, end)",

        ("data.index", 1) => "data.index(sub)",
        ("data.index", 2) => "data.index(sub, start)",
        ("data.index", _) => "data.index(sub, start, end)",
        ("data.rindex", 1) => "data.rindex(sub)",
        ("data.rindex", 2) => "data.rindex(sub, start)",
        ("data.rindex", _) => "data.rindex(sub, start, end)",

        (_, 1) => "data.count(sub)",
        (_, 2) => "data.count(sub, start)",
        _ => "data.count(sub, start, end)",
    };
    (takes, Type::Int, written)
}
