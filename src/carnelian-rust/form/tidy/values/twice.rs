//! Values that say something twice.

use std::collections::HashSet;

use crate::form::inline::holds;
use crate::form::questions::Known;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, each_value};
use crate::form::tidy::values::adding::adding;
use crate::form::tidy::values::blocks::{copied_once, one_case};
use crate::form::tidy::values::chains::{looks_there, once};
use crate::form::tidy::values::handles::handles;

/// Methods that a value gives by itself where a reference to it would.
const BY_ITSELF: [&str; 20] = [
    "as_deref",
    "as_ref",
    "borrow",
    "borrow_mut",
    "clone",
    "contains",
    "contains_key",
    "get",
    "insert",
    "is_empty",
    "is_none",
    "is_some",
    "iter",
    "join",
    "keys",
    "len",
    "push",
    "remove",
    "to_vec",
    "values",
];

/// Leaves out what changes nothing in all values of these lines.
pub fn values(lines: &mut Vec<Stmt>, known: &Known) {
    each_block(lines, &mut |lines| {
        copied_once(lines);
        lines.iter_mut().for_each(one_case);
    });
    handles(lines, known);

    each_value(lines, &mut |value| shorter(value, &known.lists));
    each_block(lines, &mut |lines| {
        // Another name for the very same thing under the same name.
        lines.retain(|line| {
            !matches!(&line.kind, StmtKind::Let { mutable: false, name, ty, value: Some(Expr::Name(from)) }
                if name == from && !ty.as_ref().is_some_and(|ty| ty.contains("dyn ")))
        });
        gives_itself(lines);
        adding(lines, known);

        for line in lines.iter_mut() {
            looks_there(line);
        }
    });
}

/// `made` in place of `made.to_vec()` at the end of the lines that made it.
fn gives_itself(lines: &mut [Stmt]) {
    let Some((last, before)) = lines.split_last_mut() else { return };
    let (StmtKind::Last(value) | StmtKind::Return(Some(value))) = &mut last.kind else { return };
    let Expr::Method { on, name: copies, .. } = &*value else { return };
    let Expr::Name(made) = &**on else { return };

    let is_it = |line: &Stmt| {
        matches!(&line.kind, StmtKind::Let { name, ty: Some(ty), value: Some(_), .. }
            if name == made && ty.starts_with("Vec<"))
    };
    if copies == "to_vec" && before.iter().any(is_it) {
        *value = (**on).clone();
    }
}

/// One value, whose parts are short already.
fn shorter(value: &mut Expr, lists: &HashSet<String>) {
    match value {
        Expr::Method { on, name, .. } if BY_ITSELF.contains(&name.as_str()) => by_itself(on),
        Expr::Written(parts) => in_rust(parts),
        Expr::Block { body, value: inner, .. } => body.retain(|line| !is_itself(line, inner)),
        _ => {}
    }

    let made = match &*value {
        Expr::Not(inner) => turned(inner),
        Expr::Written(parts) => match parts.as_slice() {
            [Ok(not), Err(one)] if not == "!" => {
                Some(turned(one).unwrap_or_else(|| Expr::Not(Box::new(one.clone()))))
            }
            _ => None,
        },

        Expr::Method { .. } => once(value, lists),
        // `{ name }` is a value of its own, which can be changed where the name cannot.
        Expr::Block { body, value: inner, .. } if body.is_empty() && !is_place(inner) => {
            Some((**inner).clone())
        }
        _ => None,
    };
    if let Some(made) = made {
        *value = made;
    }
}

/// What `!value` is where the value says `!` itself.
fn turned(value: &Expr) -> Option<Expr> {
    match value {
        Expr::Not(twice) => Some((**twice).clone()),
        Expr::Written(parts) => match parts.as_slice() {
            [Ok(not), Err(one), Ok(ask)] if not == "!" && !ask.contains(' ') => {
                Some(Expr::Written(vec![Err(one.clone()), Ok(ask.clone())]))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `x` for `&x` and `&mut x`, and for `*x` where `x` is what a pointer gives.
fn by_itself(on: &mut Box<Expr>) {
    let inner = match &**on {
        Expr::Borrow(inner) => inner,
        Expr::BorrowMut(inner) if is_place(inner) => inner,
        _ => return,
    };
    let inner = match &**inner {
        Expr::Deref(opened) if holds(opened) => opened,
        Expr::Deref(_) => return,
        _ => inner,
    };
    *on = inner.clone();
}

/// Whether a value is a variable, a field of one, or what is behind a pointer.
fn is_place(value: &Expr) -> bool {
    match value {
        Expr::Field { of, .. } => is_place(of),
        Expr::Deref(inner) => holds(inner),
        value => matches!(value, Expr::Name(_)),
    }
}

/// The same in Rust that is written out: `(&x).len()`, with the brackets around `&x` made by who prints it.
fn in_rust(parts: &mut [Result<String, Expr>]) {
    for at in 1..parts.len() {
        let (before, behind) = parts.split_at_mut(at);
        let (Some(Err(on)), Some(Ok(text))) = (before.last_mut(), behind.first()) else { continue };
        let name = text.strip_prefix('.').and_then(|text| text.split('(').next());
        if name.is_some_and(|name| BY_ITSELF.contains(&name)) {
            let mut one = Box::new(std::mem::replace(on, Expr::Unit));
            by_itself(&mut one);
            *on = *one;
        }
    }
}

/// `let n = n;` before a function that has a copy of it for itself.
fn is_itself(line: &Stmt, made: &Expr) -> bool {
    let is_kept =
        matches!(made, Expr::Call { args, .. } if matches!(args.as_slice(), [Expr::Stored { .. }]));
    is_kept
        && matches!(&line.kind, StmtKind::Let { mutable: false, name, value: Some(Expr::Name(from)), .. }
            if name == from)
}
