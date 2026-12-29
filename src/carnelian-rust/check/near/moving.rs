//! The same things under the names that another file has for them.

use crate::check::checker::Head;
use crate::program::{Const, Expr, ExprKind, Param};
use crate::types::builtins::ERRORS;
use crate::types::{Named, Type};

/// The word that leads to what a file stands in.
const ABOVE: &str = "super";

/// The name of something in a file, as another one sees it from which `path` leads to that file.
pub fn moved(path: &str, name: &str) -> String {
    // What a crate or the language has is there from everywhere.
    let is_of_a_crate = name.contains("::") && !name.starts_with(ABOVE);
    if is_of_a_crate || ERRORS.contains(&name) {
        return name.to_owned();
    }

    let mut way: Vec<&str> = path.split("::").collect();
    for step in name.split("::") {
        match way.last() {
            Some(last) if step == ABOVE && *last != ABOVE => {
                way.pop();
            }
            _ => way.push(step),
        }
    }
    way.join("::")
}

/// The same for the names of a function and its class.
pub fn moved_key(path: &str, (class, name): &(Option<String>, String)) -> (Option<String>, String) {
    match class {
        Some(class) => (Some(moved(path, class)), name.clone()),
        None => (None, moved(path, name)),
    }
}

/// The same type.
pub fn moved_type(path: &str, ty: &Type) -> Type {
    let inner = |ty: &Type| Box::new(moved_type(path, ty));

    match ty {
        Type::Class(name) => Type::Class(moved(path, name)),
        Type::Enum(one) => {
            Type::Enum(Box::new(Named { name: moved(path, &one.name), ..(**one).clone() }))
        }
        Type::List(item) => Type::List(inner(item)),
        Type::Set(item) => Type::Set(inner(item)),
        Type::Maybe(item) => Type::Maybe(inner(item)),
        Type::Dict(key, value) => Type::Dict(inner(key), inner(value)),
        Type::Tuple(parts) => Type::Tuple(parts.iter().map(|ty| moved_type(path, ty)).collect()),
        ty => ty.clone(),
    }
}

/// What the same function takes and gives.
pub fn moved_head(path: &str, head: &Head) -> Head {
    let params = head.params.iter().map(|param| {
        let mut param = Param { ty: moved_type(path, &param.ty), ..param.clone() };
        if let Some(default) = &mut param.default {
            default.value = moved_value(path, &default.value);
        }
        param
    });

    Head {
        params: params.collect(),
        gives: moved_type(path, &head.gives),
        raises: head.raises.iter().map(|error| moved(path, error)).collect(),
        ..head.clone()
    }
}

/// The same value of a whole file.
pub fn moved_const(path: &str, one: &Const) -> Const {
    Const { name: moved(path, &one.name), value: moved_value(path, &one.value), ..one.clone() }
}

/// The same value, which is written out.
fn moved_value(path: &str, value: &Expr) -> Expr {
    let one = |value: &Expr| Box::new(moved_value(path, value));
    let all = |values: &[Expr]| values.iter().map(|value| moved_value(path, value)).collect();

    let kind = match &value.kind {
        ExprKind::Const(name) => ExprKind::Const(moved(path, name)),
        ExprKind::Variant { of, name, args } => {
            ExprKind::Variant { of: moved(path, of), name: name.clone(), args: all(args) }
        }

        ExprKind::List(items) => ExprKind::List(all(items)),
        ExprKind::Set(items) => ExprKind::Set(all(items)),
        ExprKind::Tuple(parts) => ExprKind::Tuple(all(parts)),
        ExprKind::Dict(entries) => {
            let entries = entries.iter();
            ExprKind::Dict(entries.map(|(key, value)| (*one(key), *one(value))).collect())
        }

        ExprKind::Some(inner) => ExprKind::Some(one(inner)),
        ExprKind::ToFloat(inner) => ExprKind::ToFloat(one(inner)),
        ExprKind::Narrowed(inner) => ExprKind::Narrowed(one(inner)),
        ExprKind::Negate(inner) => ExprKind::Negate(one(inner)),
        kind => kind.clone(),
    };
    Expr { kind, ty: moved_type(path, &value.ty), span: value.span }
}
