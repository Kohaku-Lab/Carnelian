//! The name that a value gets, of all that would do.

use std::collections::HashSet;

use crate::form::plain::Plain;
use crate::form::rust::Stmt;
use crate::form::tidy::names::binding::{each_name, Given};
use crate::form::tidy::names::called::content::{content, lettered, owner, Near};
use crate::form::tidy::names::called::known::by_type;
use crate::form::tidy::names::called::nouns::single;
use crate::form::tidy::names::called::purpose::{purpose, role};
use crate::form::tidy::names::called::said::said;
use crate::program::Program;
use crate::types::rust::{choose, has_upper, snake_name, RustKind};

/// Gives each value without a name in the program one that says what it is.
pub fn called(lines: &mut [Stmt], plain: &Plain) {
    let unnamed = plain.names.unnamed(plain.body);
    let program = plain.program;
    each_name(lines, &mut |given, scope| {
        unnamed.contains(given.name).then(|| name_for(given, scope, program))
    });
}

/// The best name that nothing in the lines behind it has. One that nobody reads keeps its `_`.
fn name_for(given: &Given, scope: &mut [Stmt], program: &Program) -> String {
    let mut taken = said(scope);
    taken.extend(given.beside.iter().cloned());
    let mark = if given.name.starts_with('_') { "_" } else { "" };
    let is_free = |name: &String| {
        let name = format!("{mark}{name}");
        !taken.contains(&name) && choose(&name, RustKind::Local, &HashSet::new()) == name
    };

    let all = names_for(given, scope, program).into_iter();
    let all = all.map(|name| if has_upper(&name) { snake_name(&name) } else { name });
    let all: Vec<String> = all.collect();

    let found = match all.iter().find(|name| is_free(name)) {
        Some(name) => name.clone(),
        None => {
            let others = all.iter().map(|name| format!("other_{name}"));
            let others: Vec<String> = others.collect();
            others.iter().find(|name| is_free(name)).unwrap_or(&others[0]).clone()
        }
    };
    choose(&format!("{mark}{found}"), RustKind::Local, &taken)
}

/// What a value could be called, the best first. There is always one.
fn names_for(given: &Given, scope: &mut [Stmt], program: &Program) -> Vec<String> {
    if given.name.starts_with("error") {
        return vec!["error".to_owned()];
    }
    if let Some(role) = role(given.name, scope) {
        return vec![role.to_owned()];
    }

    let near = Near { before: given.before, program };
    let what = given.value.and_then(|value| content(value, near).or_else(|| lettered(value, near)));
    let what = match given.is_item {
        true if what.as_deref() == Some("range") => Some("index".to_owned()),
        true => what.and_then(|all| single(&all)),
        false => what,
    };
    let what = given.field.map(str::to_owned).or(what);
    let goes_to = purpose(given.name, scope, program);

    let whole = given.value.and_then(|value| owner(value, near));
    let of = what.as_ref().zip(whole).filter(|(what, whole)| *what != whole);
    let of = of.map(|(what, whole)| format!("{whole}_{what}"));

    let mut all: Vec<String> = [what, goes_to, of].into_iter().flatten().collect();
    if all.is_empty() {
        all.push(by_type(given.ty, given.value));
    }
    all
}
