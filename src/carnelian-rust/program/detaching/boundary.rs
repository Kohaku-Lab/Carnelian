//! What goes into a call without the GIL, and what comes out of it.

use crate::program::detaching::Reason;
use crate::program::{Function, Mode, Param};
use crate::types::Type;

/// Whether a type is an object that Python may have, too, or may lead to one.
pub fn is_object(ty: &Type) -> bool {
    matches!(ty, Type::Class(..) | Type::Enum(_) | Type::Any(..) | Type::Function(_))
}

/// Whether a type is a container that lives behind a pointer.
pub fn is_container(ty: &Type) -> bool {
    matches!(ty, Type::List(_) | Type::Dict(..) | Type::Set(_))
}

/// How many containers a value of this type has, where all of the same place count as one.
pub fn containers(ty: &Type) -> usize {
    match ty {
        Type::List(item) | Type::Dict(_, item) => 1 + containers(item),
        Type::Set(_) => 1,
        Type::Maybe(inner) => containers(inner),
        Type::Tuple(parts) => parts.iter().map(containers).sum(),
        _ => 0,
    }
}

/// What in the head of a function cannot go over as plain data.
pub fn refused(one: &Function) -> Option<Reason> {
    if one.lent.is_some() {
        return Some(Reason::new("gives a `view`", one.span));
    }

    let param = one.params.iter().find_map(parameter);
    let gives = one.gives_own.as_deref().unwrap_or(&one.gives);
    let what = param.or_else(|| (!is_data(gives)).then(|| "gives more than plain data".to_owned()));
    what.map(|what| Reason::new(what, one.span))
}

/// What is wrong with a parameter, if something is.
fn parameter(one: &Param) -> Option<String> {
    let name = &one.name;
    if !is_data(&one.ty) {
        return Some(format!("gets more than plain data as `{name}`"));
    }

    // A container inside may change or move, and data does not tell which one it was.
    let word = match one.mode {
        Mode::Read => return None,
        Mode::Mutable => "mutable",
        Mode::Take => "own",
    };
    let is_whole = one.mode == Mode::Take || is_container(&one.ty);
    let is_flat = containers(&one.ty) <= 1;
    (!is_whole || !is_flat).then(|| format!("has containers inside of the `{word}` `{name}`"))
}

/// Whether a type is data through and through.
fn is_data(ty: &Type) -> bool {
    match ty {
        Type::List(inner) | Type::Set(inner) | Type::Maybe(inner) => is_data(inner),
        Type::Dict(key, value) => is_data(key) && is_data(value),
        Type::Tuple(parts) => parts.iter().all(is_data),

        Type::Int | Type::BigInt | Type::Float | Type::Bool | Type::None => true,
        Type::Str | Type::Bytes | Type::Sized(_) | Type::Distinct(..) => true,
        _ => false,
    }
}
