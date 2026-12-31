//! Where the fields of an object stand that its class has from those above.

use crate::layout::{data_name, field_name};
use crate::program::{Class, Program};
use crate::types::{short, Type};

/// The part of an object that it has as one of the class above.
pub struct Above<'a> {
    pub class: &'a Class,
    /// The member of the data that has this part. No field of the program has this name.
    pub name: String,
}

/// The class above another one, whose data stands in that of the other one. An error is flat.
pub fn above<'a>(program: &'a Program, class: &Class) -> Option<Above<'a>> {
    let parent = class.parent.as_ref().filter(|_| !class.is_error)?;
    let above = find(program, parent)?;

    let mut name = field_name(&in_words(short(parent)));
    while class.fields.iter().any(|field| field_name(&field.name) == name) {
        name.push('_');
    }
    Some(Above { class: above, name })
}

/// The members that lead to each part of an object, the nearest first: its name, the type and how many of the
/// fields it has.
pub fn parts_above(program: &Program, class: &Class) -> Vec<(String, String, usize)> {
    let mut all = Vec::new();
    let mut next = above(program, class);
    while let Some(one) = next {
        all.push((one.name, data_name(&one.class.name), one.class.fields.len()));
        next = above(program, one.class);
    }
    all
}

/// The way to a field from the data of a class, with a point before each further member.
pub fn field_path(program: &Program, class: &str, field: &str) -> String {
    let mut path = String::new();
    let Some(one) = find(program, class) else { return field_name(field) };
    let Some(at) = one.fields.iter().position(|one| one.name == field) else {
        return field_name(field);
    };

    for (name, _, count) in parts_above(program, one) {
        if at < count {
            path += &name;
            path.push('.');
        }
    }
    path + &field_name(field)
}

/// The handle that a method which compares takes, where that is for a class above its own.
pub fn compared_as(program: &Program, class: &str, method: &str) -> Option<String> {
    let one = find(program, class)?;
    let method = one.methods.iter().find(|one| one.name == method && one.above_of.is_none())?;
    match &method.params.first()?.ty {
        Type::Class(name, _) if name.path != class => Some(super::handle_name(name)),
        _ => None,
    }
}

/// A class that the program knows.
fn find<'a>(program: &'a Program, name: &str) -> Option<&'a Class> {
    program.classes.iter().chain(&program.others).find(|one| one.name.path == name)
}

/// `SmallShop` as `small_shop`.
fn in_words(name: &str) -> String {
    let mut out = String::new();
    let mut was_small = false;
    for one in name.trim_start_matches('_').chars() {
        if one.is_uppercase() && was_small {
            out.push('_');
        }
        was_small = !one.is_uppercase();
        out.extend(one.to_lowercase());
    }
    out
}
