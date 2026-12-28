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
        Type::Dict(key, value) => of_dict(method, key, value, count),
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
        Method::Clear => (vec![], Type::None, "xs.clear()"),
        _ => (vec![], Type::None, "xs.reverse()"),
    }
}

/// The form of a method of a dict.
fn of_dict(
    method: Method,
    key: &Type,
    value: &Type,
    count: usize,
) -> (Vec<Type>, Type, &'static str) {
    let (key, value) = (key.clone(), value.clone());

    match method {
        Method::Get if count == 1 => (vec![key], value.or_none(), "d.get(key)"),
        Method::Get => (vec![key, value.clone()], value, "d.get(key, default)"),
        Method::Pop => (vec![key], value, "d.pop(key)"),
        _ => (vec![], Type::None, "d.clear()"),
    }
}

/// The form of a method of a text.
fn of_text(method: Method, count: usize) -> (Vec<Type>, Type, &'static str) {
    let texts = Type::List(Box::new(Type::Str));

    match method {
        Method::Chars => (vec![], texts, "text.chars()"),
        Method::Split if count == 0 => (vec![], texts, "text.split()"),
        Method::Split => (vec![Type::Str], texts, "text.split(between)"),
        Method::Join => (vec![texts], Type::Str, "between.join(texts)"),
        Method::Replace => (vec![Type::Str, Type::Str], Type::Str, "text.replace(old, new)"),

        Method::StartsWith => (vec![Type::Str], Type::Bool, "text.startswith(start)"),
        Method::EndsWith => (vec![Type::Str], Type::Bool, "text.endswith(end)"),
        Method::Lower => (vec![], Type::Str, "text.lower()"),
        Method::Upper => (vec![], Type::Str, "text.upper()"),
        _ => (vec![], Type::Str, "text.strip()"),
    }
}
