//! What the methods of the language take and give.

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
        Type::Bytes => of_bytes(method),
        _ => of_text(method, count),
    };
    Form { takes, gives, written }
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
        Method::Get if count == 1 => (vec![key], value.or_none(), "d.get(key)"),
        Method::Get => (vec![key, value.clone()], value, "d.get(key, default)"),
        Method::Pop if count == 1 => (vec![key], value, "d.pop(key)"),
        Method::Pop => (vec![key, value.clone()], value, "d.pop(key, default)"),

        Method::PopItem => (vec![], Type::Tuple(vec![key, value]), "d.popitem()"),
        Method::SetDefault if count == 1 && matches!(value, Type::Maybe(_)) => {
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

/// The form of a method of bytes.
fn of_bytes(method: Method) -> (Vec<Type>, Type, &'static str) {
    match method {
        Method::Decode => (vec![], Type::Str, "data.decode()"),
        _ => (vec![], Type::Str, "data.hex()"),
    }
}

/// The form of a method of a text.
fn of_text(method: Method, count: usize) -> (Vec<Type>, Type, &'static str) {
    let texts = Type::List(Box::new(Type::Str));

    match method {
        Method::Chars => (vec![], texts, "text.chars()"),
        Method::Split if count == 0 => (vec![], texts, "text.split()"),
        Method::Split => (vec![Type::Str], texts, "text.split(between)"),
        Method::SplitLines if count == 0 => (vec![], texts, "text.splitlines()"),
        Method::SplitLines => (vec![Type::Bool], texts, "text.splitlines(keepends)"),
        Method::Join => (vec![texts], Type::Str, "between.join(texts)"),
        Method::Replace => (vec![Type::Str, Type::Str], Type::Str, "text.replace(old, new)"),

        Method::Find => of_text_search("text.find", count),
        Method::Index => of_text_search("text.index", count),
        Method::Count => of_text_search("text.count", count),
        Method::Ljust => of_text_pad("text.ljust", count),
        Method::Rjust => of_text_pad("text.rjust", count),
        Method::Center => of_text_pad("text.center", count),

        Method::StartsWith => (vec![Type::Str], Type::Bool, "text.startswith(start)"),
        Method::EndsWith => (vec![Type::Str], Type::Bool, "text.endswith(end)"),
        Method::RemovePrefix => (vec![Type::Str], Type::Str, "text.removeprefix(prefix)"),
        Method::RemoveSuffix => (vec![Type::Str], Type::Str, "text.removesuffix(suffix)"),
        Method::Zfill => (vec![Type::Int], Type::Str, "text.zfill(width)"),

        Method::IsDigit => (vec![], Type::Bool, "text.isdigit()"),
        Method::IsAlpha => (vec![], Type::Bool, "text.isalpha()"),
        Method::IsSpace => (vec![], Type::Bool, "text.isspace()"),
        Method::Encode => (vec![], Type::Bytes, "text.encode()"),
        Method::Lower => (vec![], Type::Str, "text.lower()"),
        Method::Upper => (vec![], Type::Str, "text.upper()"),
        Method::Title => (vec![], Type::Str, "text.title()"),
        Method::Capitalize => (vec![], Type::Str, "text.capitalize()"),
        _ => (vec![], Type::Str, "text.strip()"),
    }
}

/// The form of `find`, `index`, or `count` on a text with 1, 2, or 3 arguments.
fn of_text_search(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    match (name, count) {
        ("text.find", 1) => (vec![Type::Str], Type::Int, "text.find(sub)"),
        ("text.find", 2) => (vec![Type::Str, Type::Int], Type::Int, "text.find(sub, start)"),
        ("text.find", _) => {
            (vec![Type::Str, Type::Int, Type::Int], Type::Int, "text.find(sub, start, end)")
        }

        ("text.index", 1) => (vec![Type::Str], Type::Int, "text.index(sub)"),
        ("text.index", 2) => (vec![Type::Str, Type::Int], Type::Int, "text.index(sub, start)"),
        ("text.index", _) => {
            (vec![Type::Str, Type::Int, Type::Int], Type::Int, "text.index(sub, start, end)")
        }

        (_, 1) => (vec![Type::Str], Type::Int, "text.count(sub)"),
        (_, 2) => (vec![Type::Str, Type::Int], Type::Int, "text.count(sub, start)"),
        _ => (vec![Type::Str, Type::Int, Type::Int], Type::Int, "text.count(sub, start, end)"),
    }
}

/// The form of `ljust`, `rjust`, or `center` on a text with 1 or 2 arguments.
fn of_text_pad(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    match (name, count) {
        ("text.ljust", 1) => (vec![Type::Int], Type::Str, "text.ljust(width)"),
        ("text.ljust", _) => (vec![Type::Int, Type::Str], Type::Str, "text.ljust(width, fill)"),
        ("text.rjust", 1) => (vec![Type::Int], Type::Str, "text.rjust(width)"),
        ("text.rjust", _) => (vec![Type::Int, Type::Str], Type::Str, "text.rjust(width, fill)"),
        (_, 1) => (vec![Type::Int], Type::Str, "text.center(width)"),
        _ => (vec![Type::Int, Type::Str], Type::Str, "text.center(width, fill)"),
    }
}
