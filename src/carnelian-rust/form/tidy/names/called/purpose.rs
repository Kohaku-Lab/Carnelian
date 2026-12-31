//! What a value is for, by where it goes.

use crate::check::INIT;
use crate::form::inline::wrapped;
use crate::form::rust::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::form::tidy::going::each_value;
use crate::form::tidy::names::called::nouns::word;
use crate::layout::{self, data_name};
use crate::program::Program;

/// The name of a value that has one role in the line that uses it: a side of an `assert`, or what a list is
/// sorted by.
pub fn role(name: &str, lines: &mut [Stmt]) -> Option<&'static str> {
    let is_it = |one: &Expr| peeled(one) == Some(name);
    let mut found = None;

    each_value(lines, &mut |value| {
        let role = match value {
            Expr::Assert { condition, .. } => match &**condition {
                Expr::Binary { sign: Sign::Comparison(_), left, right } => side(is_it, left, right),
                _ => None,
            },

            Expr::Help { helper: Helper::SortByKeys, args } => {
                args.get(1).is_some_and(is_it).then_some("keys")
            }
            _ => None,
        };

        found = found.or(role);
    });
    found
}

/// The side on which a value stands, if both sides have a name for this only.
fn side(is_it: impl Fn(&Expr) -> bool, left: &Expr, right: &Expr) -> Option<&'static str> {
    let waits = |one: &Expr| {
        let name = peeled(one).unwrap_or_default();
        matches!(name, "left" | "other_left")
            || name.strip_prefix('t').is_some_and(|rest| rest.parse::<usize>().is_ok())
    };
    match (is_it(left), is_it(right)) {
        (true, false) if waits(right) => Some("left"),
        (false, true) if waits(left) => Some("right"),
        _ => None,
    }
}

/// The field or the parameter of the program that a value goes to.
pub fn purpose(name: &str, lines: &mut [Stmt], program: &Program) -> Option<String> {
    let mut found = None;
    for line in lines.iter() {
        if let StmtKind::Assign { place: Expr::Field { name: field, .. }, value } = &line.kind {
            if peeled(value) == Some(name) && found.is_none() {
                found = Some(field.clone());
            }
        }
    }

    each_value(lines, &mut |value| {
        let goes_to = match value {
            Expr::Call { function, args } => {
                let at = args.iter().position(|arg| peeled(arg) == Some(name));
                at.and_then(|at| takes(program, function)?.into_iter().nth(at))
            }

            Expr::Record { fields, .. } => {
                let mut fields = fields.iter();
                fields
                    .find(|(_, value)| peeled(value) == Some(name))
                    .map(|(field, _)| field.clone())
            }
            _ => None,
        };

        found = found.take().or(goes_to);
    });
    found.and_then(|name| word(&name))
}

/// The names of what a function of the program takes, by the name of that in Rust.
fn takes(program: &Program, function: &str) -> Option<Vec<String>> {
    let named = |all: &[crate::program::Param]| all.iter().map(|one| one.name.clone()).collect();
    let Some(owner) = function.strip_suffix("::new") else {
        let is_it = |one: &&crate::program::Function| {
            one.name != INIT && one.receiver.is_none() && layout::name(&one.name) == function
        };
        return program.functions.iter().find(is_it).map(|one| named(&one.params));
    };

    let owner = owner.strip_suffix("Ref").unwrap_or(owner);
    let class = program.classes.iter().find(|one| data_name(&one.name) == owner)?;
    Some(match &class.maker {
        Some(maker) => named(&maker.params),
        None => named(&class.fields),
    })
}

/// The name that is all of a value but for what only passes it on.
fn peeled(value: &Expr) -> Option<&str> {
    match value {
        Expr::Name(name) => Some(name),
        Expr::Borrow(of) | Expr::BorrowMut(of) | Expr::Deref(of) => peeled(of),
        Expr::Method { on, name, args } if args.is_empty() => {
            matches!(name.as_str(), "clone" | "as_str" | "to_owned").then(|| peeled(on))?
        }
        Expr::Call { function, args } if function.ends_with("Ref::from") => {
            args.first().and_then(peeled)
        }
        _ => wrapped(value).and_then(peeled),
    }
}
