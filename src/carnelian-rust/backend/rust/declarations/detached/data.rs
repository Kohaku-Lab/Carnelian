//! The expressions that take data into objects, and objects into data.

use crate::program::containers;
use crate::types::Type;

/// Data of an argument as the program has it, with a pointer at every container.
pub fn given(ty: &Type, value: &str, seen: &str) -> String {
    if containers(ty) == 0 {
        return value.to_owned();
    }

    match ty {
        Type::List(_) | Type::Dict(..) | Type::Set(_) => {
            match each(ty, value, &|item| given(item, "one", seen)) {
                Some(all) => format!("{seen}.given(|{seen}| {all})"),
                None => format!("{seen}.given(|_| {value})"),
            }
        }
        _ => around(ty, value, &|part, name| given(part, name, seen)),
    }
}

/// The data of a result. The outer container of an `own` one has no pointer.
pub fn gone(ty: &Type, value: &str, seen: &str, is_own: bool) -> String {
    if containers(ty) == 0 {
        return value.to_owned();
    }

    match ty {
        Type::List(_) | Type::Dict(..) | Type::Set(_) => {
            let way = if is_own { "alone" } else { "gone" };
            match each(ty, "all", &|item| gone(item, "one", seen, false)) {
                Some(all) => format!("{seen}.{way}({value}, |all, {seen}| {all})"),
                None => format!("{seen}.{way}({value}, |all, _| all)"),
            }
        }
        _ => around(ty, value, &|part, name| gone(part, name, seen, false)),
    }
}

/// A container with something else for each of its items, if these have containers in them.
fn each(ty: &Type, value: &str, item: &dyn Fn(&Type) -> String) -> Option<String> {
    match ty {
        Type::List(of) if containers(of) > 0 => {
            Some(format!("{value}.into_iter().map(|one| {}).collect()", item(of)))
        }
        Type::Dict(_, of) if containers(of) > 0 => {
            Some(format!("{value}.into_iter().map(|(key, one)| (key, {})).collect()", item(of)))
        }
        _ => None,
    }
}

/// An optional value or a tuple, with something else for each part.
fn around(ty: &Type, value: &str, part: &dyn Fn(&Type, &str) -> String) -> String {
    match ty {
        Type::Maybe(inner) => format!("{value}.map(|one| {})", part(inner, "one")),
        Type::Tuple(parts) => {
            let names: String = (0..parts.len()).map(|at| format!("part{at},")).collect();
            let made =
                parts.iter().enumerate().map(|(at, ty)| part(ty, &format!("part{at}")) + ",");
            format!("{{ let ({names}) = {value}; ({}) }}", made.collect::<String>())
        }
        _ => value.to_owned(),
    }
}
