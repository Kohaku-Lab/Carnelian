//! The same things under the names that another file has for them.

use crate::check::checker::Head;
use crate::program::{Const, Expr, Param};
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
    ty.mapped(&mut |ty| match ty {
        Type::Class(mut name, args) => {
            std::sync::Arc::make_mut(&mut name).path = moved(path, &name);
            Type::Class(name, args)
        }
        Type::Distinct(name, base) => Type::Distinct(moved(path, &name), base),
        Type::Any(name, is_class) => Type::Any(moved(path, &name), is_class),
        Type::Enum(mut one) if !one.members.is_empty() => {
            one.members = one.members.iter().map(|ty| moved_type(path, ty)).collect();
            Type::Enum(one)
        }
        Type::Enum(one) => Type::Enum(Box::new(Named { name: moved(path, &one.name), ..*one })),

        Type::Iterator(mut one) => {
            move_errors(path, &mut one);
            Type::Iterator(one)
        }
        Type::Function(mut one) => {
            move_errors(path, &mut one);
            Type::Function(one)
        }

        Type::Param(mut one) => {
            one.traits.iter_mut().for_each(|name| *name = moved(path, name));
            Type::Param(one)
        }
        ty => ty,
    })
}

/// The errors of a callback or an iterator, including the defining module's parse error.
fn move_errors(path: &str, one: &mut crate::types::Signature) {
    one.raises.iter_mut().for_each(|name| *name = moved(path, name));
    one.failure = one.failure.take().map(|name| match name.as_str() {
        "crn::ParseError" => format!("{path}::ParseError"),
        _ => moved(path, &name),
    });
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
        gives_own: head.gives_own.as_ref().map(|ty| Box::new(moved_type(path, ty))),
        makes: head.makes.as_ref().map(|one| Box::new(moved_head(path, one))),
        raises: head.raises.iter().map(|error| moved(path, error)).collect(),
        cleanup: head.cleanup.iter().map(|(error, at)| (moved(path, error), at.clone())).collect(),
        ..head.clone()
    }
}

/// The same value of a whole file.
pub fn moved_const(path: &str, one: &Const) -> Const {
    Const { name: moved(path, &one.name), value: moved_value(path, &one.value), ..one.clone() }
}

/// The same value, which is written out.
fn moved_value(path: &str, value: &Expr) -> Expr {
    value.rewritten(&|name| moved(path, name), &|ty| moved_type(path, ty))
}
