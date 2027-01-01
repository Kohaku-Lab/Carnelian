//! What the open types of a class have to do so that two of its objects can be compared by their fields.

use std::cell::RefCell;

use crate::form::declarations::functions::{bound, brackets};
use crate::program::{Class, Program};
use crate::types::Type;

/// What a comparison does with a value of an open type.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    Compare,
    Copy,
}

/// The bounds for such a comparison, where they are not what Rust asks for by itself: that every open type can be
/// compared. A class inside may say itself when two of it are equal, and its method needs other things.
pub fn bounds(program: &Program, one: &Class) -> Option<String> {
    let compared = asked(program, one, Does::Compare, &mut Vec::new());
    let copied = asked(program, one, Does::Copy, &mut Vec::new());
    let is_plain = one.generics.iter().all(|param| compared.contains(&param.name.as_str()));
    if one.generics.is_empty() || is_plain && !says(program, one, &mut Vec::new()) {
        return None;
    }

    let params = one.generics.iter().map(|param| {
        let mut param = param.clone();
        param.can.equal |= compared.contains(&param.name.as_str());
        bound(&param, copied.contains(&param.name.as_str()))
    });
    Some(brackets(params))
}

/// The open types of a class with which a comparison of two of its objects does this.
fn asked<'a>(
    program: &'a Program,
    one: &'a Class,
    does: Does,
    seen: &mut Vec<&'a str>,
) -> Vec<&'a str> {
    if seen.contains(&one.name.path.as_str()) {
        return Vec::new();
    }
    seen.push(&one.name.path);
    if one.says.equal {
        let own = one.methods.iter().filter(|one| one.name == "__eq__" && does == Does::Copy);
        return own.flat_map(|method| &method.copied_types).map(String::as_str).collect();
    }

    // What is asked of an open type of a class inside is asked of what stands for it here.
    let mut given = Vec::new();
    for (inner, args) in one.fields.iter().flat_map(|field| classes(program, &field.ty)) {
        let inside = asked(program, inner, does, seen);
        let params = inner.generics.iter().zip(args);
        given.extend(params.filter(|(param, _)| inside.contains(&param.name.as_str())));
    }

    let is_it = |ty: &Type, name: &str| {
        ty.has(&|part| matches!(part, Type::Param(param) if param.name == name))
    };
    let names = one.generics.iter().map(|param| param.name.as_str());
    let is_asked = |name: &&str| {
        let is_here = || one.fields.iter().any(|field| stands(&field.ty, name));
        does == Does::Compare && is_here() || given.iter().any(|(_, ty)| is_it(ty, name))
    };
    names.filter(is_asked).collect()
}

/// Whether an open type stands in this one, and not only in what a class is made for.
fn stands(ty: &Type, name: &str) -> bool {
    match ty {
        Type::Param(one) => one.name == name,
        Type::Maybe(one) | Type::List(one) | Type::Set(one) | Type::Own(one) => stands(one, name),
        Type::Dict(key, one) => stands(key, name) || stands(one, name),
        Type::Tuple(all) => all.iter().any(|one| stands(one, name)),
        Type::Class(..) => false,
        ty => ty.has(&|part| matches!(part, Type::Param(one) if one.name == name)),
    }
}

/// Whether a generic class inside of this one has an `__eq__`.
fn says<'a>(program: &'a Program, one: &'a Class, seen: &mut Vec<&'a str>) -> bool {
    let inside = one.fields.iter().flat_map(|field| classes(program, &field.ty));
    inside.into_iter().any(|(one, _)| {
        if seen.contains(&one.name.path.as_str()) {
            return false;
        }
        seen.push(&one.name.path);
        one.says.equal || says(program, one, seen)
    })
}

/// The generic classes in a type, each with what its open types are there.
fn classes<'a>(program: &'a Program, ty: &Type) -> Vec<(&'a Class, Vec<Type>)> {
    let found = RefCell::new(Vec::new());
    let class = |path: &str| {
        let mut all = program.classes.iter().chain(&program.others);
        all.find(|one| one.name.path == path)
    };

    ty.has(&|part| {
        if let Type::Class(name, args) = part {
            let one = class(&name.path).filter(|_| !args.is_empty());
            found.borrow_mut().extend(one.map(|one| (one, args.clone())));
        }
        false
    });
    found.into_inner()
}
