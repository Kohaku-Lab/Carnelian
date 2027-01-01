//! What the open types of a class have to do so that two of its objects can be compared by their fields.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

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
    if one.generics.is_empty() {
        return None;
    }

    let [compared, copied] = [Does::Compare, Does::Copy].map(|does| asked(program, does));
    let is_asked = |all: &BTreeMap<&str, BTreeSet<&str>>, name: &str| {
        all.get(one.name.path.as_str()).is_some_and(|all| all.contains(name))
    };
    let is_plain = one.generics.iter().all(|param| is_asked(&compared, &param.name));
    if is_plain && !says(program, one, &mut Vec::new()) {
        return None;
    }

    let params = one.generics.iter().map(|param| {
        let mut param = param.clone();
        param.can.equal |= is_asked(&compared, &param.name);
        bound(&param, is_asked(&copied, &param.name))
    });
    Some(brackets(params))
}

/// The open types of each generic class with which a comparison of two of its objects does this. Classes may lead to
/// each other, so this goes on until nobody asks for more.
fn asked(program: &Program, does: Does) -> BTreeMap<&str, BTreeSet<&str>> {
    let all = || program.classes.iter().chain(&program.others);
    let generic = || all().filter(|one| !one.generics.is_empty());
    let mut asked: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();

    for one in generic().filter(|one| one.says.equal && does == Does::Copy) {
        let own = one.methods.iter().filter(|method| method.name == "__eq__");
        let copied = own.flat_map(|method| &method.copied_types).map(String::as_str);
        asked.insert(&one.name.path, copied.collect());
    }

    loop {
        let mut is_done = true;
        for one in generic().filter(|one| !one.says.equal) {
            let more = asked_by_fields(program, one, does, &asked);
            let known = asked.entry(&one.name.path).or_default();
            is_done &= more.iter().all(|name| known.contains(name));
            known.extend(more);
        }
        if is_done {
            return asked;
        }
    }
}

/// The same for one class whose fields are compared, as far as it is known for those inside.
fn asked_by_fields<'a>(
    program: &'a Program,
    one: &'a Class,
    does: Does,
    asked: &BTreeMap<&str, BTreeSet<&str>>,
) -> Vec<&'a str> {
    // What is asked of an open type of a class inside is asked of what stands for it here.
    let mut given = Vec::new();
    for (inner, args) in one.fields.iter().flat_map(|field| classes(program, &field.ty)) {
        let Some(inside) = asked.get(inner.name.path.as_str()) else { continue };
        let params = inner.generics.iter().zip(args);
        let params = params.filter(|(param, _)| inside.contains(param.name.as_str()));
        given.extend(params.map(|(_, ty)| ty));
    }

    let names = one.generics.iter().map(|param| param.name.as_str());
    let is_asked = |name: &&str| {
        let is_it = |part: &Type| matches!(part, Type::Param(param) if param.name == *name);
        let is_here = || one.fields.iter().any(|field| stands(&field.ty, name));
        does == Does::Compare && is_here() || given.iter().any(|ty| ty.has(&is_it))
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
