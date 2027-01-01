//! What the methods of the language take and give.

mod bytes;
mod texts;

use crate::types::builtins::Method;
use crate::types::Type;

/// What a method takes and gives, and how it is written.
pub struct Form {
    pub takes: Vec<Type>,
    pub gives: Type,
    pub written: &'static str,
}

/// The form of a method of `of`, when it is called with `count` values.
pub fn form(method: Method, of: &Type, count: usize) -> Form {
    let (takes, gives, written) = match of {
        Type::List(item) => of_list(method, of, item, count),
        Type::Dict(key, value) => of_dict(method, of, key, value, count),
        Type::Set(item) => of_set(method, of, item),
        Type::Str | Type::Bytes if method == Method::Replace && count == 3 => {
            let takes = vec![of.clone(), of.clone(), Type::Int];
            (takes, of.clone(), "text.replace(old, new, count)")
        }

        Type::Bytes => bytes::of_bytes(method, count),
        Type::Int => of_int(method),
        Type::Float => (vec![], Type::Bool, "x.is_integer()"),
        Type::Tuple(parts) => of_tuple(method, &parts[0], count),
        _ => texts::of_text(method, count),
    };

    // What comes out of a list is used like something behind a pointer.
    let gives = gives.held().clone();
    Form { takes, gives, written }
}

/// Whether `label` is an accepted keyword argument at position `at` for `method`.
pub fn accepts_keyword(method: Method, at: usize, label: &str) -> bool {
    (method == Method::Replace && at == 2 && label == "count")
        || (method == Method::SplitLines && label == "keepends")
        || (method == Method::ExpandTabs && label == "tabsize")
        || (matches!(method, Method::Split | Method::Rsplit)
            && ((at == 0 && label == "sep") || (at == 1 && label == "maxsplit")))
}

/// A hint pointing to the Carnelian way when a Python method is intentionally omitted.
pub fn replaced_method(ty: &Type, name: &str) -> Option<(&'static str, &'static str)> {
    match (ty, name) {
        (Type::Str, "format") => Some(("use an f-string", "f\"...{value}...\"")),
        (Type::Str, "isnumeric" | "isdecimal") => Some(("use `isdigit`", "text.isdigit()")),
        (Type::Str, "translate" | "maketrans") => Some(("use `replace`", "text.replace(old, new)")),
        (Type::Bytes, "fromhex") => {
            Some(("use `std.encoding.hex`", "from std.encoding.hex import decode"))
        }
        (Type::Bytes, "translate" | "maketrans") => {
            Some(("use `replace`", "data.replace(old, new)"))
        }

        (Type::Int, "to_bytes") => {
            Some(("use `std.bytes`", "from std.bytes import ByteBuffer, ByteOrder"))
        }
        (Type::Int, "from_bytes") => {
            Some(("use `std.bytes`", "from std.bytes import ByteOrder, ByteReader"))
        }

        (Type::Tuple(parts), "count" | "index")
            if parts.len() > 1 && parts.iter().any(|one| one != &parts[0]) =>
        {
            Some(("only when every item has the same type", "(a, b).count(x)"))
        }
        _ => None,
    }
}

/// The form of a method of a list, which holds `item`.
fn of_list(
    method: Method,
    list: &Type,
    item: &Type,
    count: usize,
) -> (Vec<Type>, Type, &'static str) {
    let item = item.clone();

    match method {
        Method::Append => (vec![item], Type::None, "xs.append(x)"),
        Method::Extend => (vec![list.clone()], Type::None, "xs.extend(ys)"),
        Method::Insert => (vec![Type::Int, item], Type::None, "xs.insert(at, x)"),
        Method::Pop if count == 0 => (vec![], item, "xs.pop()"),
        Method::Pop => (vec![Type::Int], item, "xs.pop(at)"),

        Method::Index if count == 1 => (vec![item], Type::Int, "xs.index(x)"),
        Method::Index if count == 2 => (vec![item, Type::Int], Type::Int, "xs.index(x, start)"),
        Method::Index => (vec![item, Type::Int, Type::Int], Type::Int, "xs.index(x, start, end)"),
        Method::Count => (vec![item], Type::Int, "xs.count(x)"),
        Method::Remove => (vec![item], Type::None, "xs.remove(x)"),
        Method::Copy => (vec![], list.clone(), "xs.copy()"),

        Method::Clear => (vec![], Type::None, "xs.clear()"),
        _ => (vec![], Type::None, "xs.reverse()"),
    }
}

/// The form of a method of a dict.
fn of_dict(
    method: Method,
    dict: &Type,
    key: &Type,
    value: &Type,
    count: usize,
) -> (Vec<Type>, Type, &'static str) {
    let (key, value) = (key.clone(), value.clone());

    match method {
        Method::Copy => (vec![], dict.clone(), "d.copy()"),
        Method::Get if count == 1 => (vec![key], value.held().clone().or_none(), "d.get(key)"),
        Method::Get => (vec![key, value.clone()], value, "d.get(key, default)"),
        Method::PopOptional => (vec![key], value.held().clone().or_none(), "d.pop(key, None)"),
        Method::Pop if count == 1 => (vec![key], value, "d.pop(key)"),
        Method::Pop => (vec![key, value.clone()], value, "d.pop(key, default)"),

        Method::PopItem => (vec![], Type::Tuple(vec![key, value]), "d.popitem()"),
        Method::SetDefault if count == 1 && matches!(value, Type::Maybe(_) | Type::None) => {
            (vec![key], value, "d.setdefault(key)")
        }
        Method::SetDefault => (vec![key, value.clone()], value, "d.setdefault(key, default)"),
        Method::Update => (vec![dict.clone()], Type::None, "d.update(other)"),
        _ => (vec![], Type::None, "d.clear()"),
    }
}

/// The form of a method of a set, which holds `item`.
fn of_set(method: Method, set: &Type, item: &Type) -> (Vec<Type>, Type, &'static str) {
    let (set, item) = (set.clone(), item.clone());

    match method {
        Method::Add => (vec![item], Type::None, "s.add(x)"),
        Method::Copy => (vec![], set, "s.copy()"),
        Method::Discard => (vec![item], Type::None, "s.discard(x)"),
        Method::Pop => (vec![], item, "s.pop()"),
        Method::Remove => (vec![item], Type::None, "s.remove(x)"),
        Method::Update => (vec![Type::List(Box::new(item))], Type::None, "s.update(xs)"),

        Method::IsDisjoint => (vec![set], Type::Bool, "s.isdisjoint(other)"),
        Method::IsSubset => (vec![set], Type::Bool, "s.issubset(other)"),
        Method::IsSuperset => (vec![set], Type::Bool, "s.issuperset(other)"),

        Method::Union => (vec![set.clone()], set, "s.union(other)"),
        Method::Intersection => (vec![set.clone()], set, "s.intersection(other)"),
        Method::Difference => (vec![set.clone()], set, "s.difference(other)"),
        Method::SymmetricDifference => (vec![set.clone()], set, "s.symmetric_difference(other)"),

        Method::IntersectionUpdate => (vec![set], Type::None, "s.intersection_update(other)"),
        Method::DifferenceUpdate => (vec![set], Type::None, "s.difference_update(other)"),
        Method::SymmetricDifferenceUpdate => {
            (vec![set], Type::None, "s.symmetric_difference_update(other)")
        }
        _ => (vec![], Type::None, "s.clear()"),
    }
}

/// The form of a method of an integer.
fn of_int(method: Method) -> (Vec<Type>, Type, &'static str) {
    match method {
        Method::BitCount => (vec![], Type::Int, "n.bit_count()"),
        _ => (vec![], Type::Int, "n.bit_length()"),
    }
}

/// The form of a method of a homogeneous tuple, whose items have type `item`.
fn of_tuple(method: Method, item: &Type, count: usize) -> (Vec<Type>, Type, &'static str) {
    let item = item.clone();
    match method {
        Method::Count => (vec![item], Type::Int, "t.count(x)"),
        Method::Index if count == 1 => (vec![item], Type::Int, "t.index(x)"),
        Method::Index if count == 2 => (vec![item, Type::Int], Type::Int, "t.index(x, start)"),
        _ => (vec![item, Type::Int, Type::Int], Type::Int, "t.index(x, start, end)"),
    }
}
