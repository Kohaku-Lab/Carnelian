//! What is in a copy that nobody else has, without another copy.

use std::collections::HashSet;

use crate::form::inline::values::finding::find;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, times, values_in};

/// `let one = of.clone().unwrap_or_else(...)` for `let maybe = of.clone(); let one = maybe.as_ref().unwrap_or_else(...).clone()`,
/// where the stop is all that stands there for nothing.
pub fn owned(lines: &mut Vec<Stmt>, temporary: &HashSet<String>) {
    each_block(lines, &mut |lines| {
        for at in (0..lines.len()).rev() {
            // What a loop asks is worked out in each round.
            let is_once = |line: &Stmt| !matches!(line.kind, StmtKind::While { .. });
            if at + 2 < lines.len() && is_once(&lines[at + 2]) {
                in_next(lines, at + 1, temporary);
            }
            if at + 1 < lines.len() && is_once(&lines[at + 1]) {
                takes_it(lines, at, temporary);
            }
        }
    });
}

/// `let one: &T = ...; use(one.clone())` with the copy in the first line, where nobody else looks at `one`.
fn in_next(lines: &mut [Stmt], at: usize, temporary: &HashSet<String>) {
    let (first, behind) = lines.split_at_mut(at + 1);
    let StmtKind::Let { mutable: false, name, ty: Some(ty), value: Some(value) } =
        &mut first[at].kind
    else {
        return;
    };
    let is_whole = |of: &&str| !of.contains(['&', '\'']) && !of.contains("dyn ");
    let Some(of) = ty.strip_prefix('&').filter(is_whole) else { return };

    // A function may run more than once, too.
    let copies = |value: &&Expr| find(value, name, &mut Vec::new()) && finds_copy(value, name);
    let is_copied = behind[0].kind.values().iter().any(copies);
    let is_new = temporary.iter().any(|of| is_part_of(value, of));
    if !is_new || times(behind, name) != 1 || !is_copied {
        return;
    }

    let (name, of) = (name.clone(), of.to_owned());
    *value = std::mem::replace(value, Expr::Unit).method("clone", vec![]);
    *ty = of;
    behind[0].kind.values_mut().into_iter().for_each(|value| {
        values_in(value, &mut |one| {
            if is_copy_of(one, |on| matches!(on, Expr::Name(on) if *on == name)) {
                *one = Expr::name(&name);
            }
        });
    });
}

/// Takes what is there out of a copy, in the line that makes that.
fn takes_it(lines: &mut [Stmt], at: usize, temporary: &HashSet<String>) {
    let (first, behind) = lines.split_at_mut(at + 1);
    let StmtKind::Let { mutable: false, name, ty: Some(ty), value: Some(value) } =
        &mut first[at].kind
    else {
        return;
    };
    let Some(of) = ty.strip_prefix("Option<").and_then(|ty| ty.strip_suffix('>')) else { return };

    let is_copy =
        matches!(value, Expr::Method { name, args, .. } if name == "clone" && args.is_empty());
    if !temporary.contains(name) || !is_copy || times(behind, name) != 1 {
        return;
    }

    // It stops before anything else happens in that line.
    let mut before = Vec::new();
    let is_next = behind[0].kind.values().iter().any(|value| find(value, name, &mut before));
    if !is_next || !before.iter().all(|one| matches!(one, Expr::Line(_) | Expr::Text(_))) {
        return;
    }

    let (name, of, mut stops) = (name.clone(), of.to_owned(), None);

    behind[0].kind.values_mut().into_iter().for_each(|value| {
        values_in(value, &mut |one| {
            if is_copy_of(one, |on| is_part_of(on, &name)) {
                stops = stop_of(one).cloned();
                *one = Expr::name(&name);
            }
        });
    });

    if let Some(stops) = stops {
        *value = std::mem::replace(value, Expr::Unit).method("unwrap_or_else", vec![stops]);
        *ty = of;
    }
}

/// Whether a value has a copy of this name in it.
fn finds_copy(value: &Expr, name: &str) -> bool {
    let mut is_there = false;
    values_in(&mut value.clone(), &mut |one| {
        is_there |= is_copy_of(one, |on| matches!(on, Expr::Name(on) if on == name));
    });
    is_there
}

/// Whether a value is `on.clone()`.
fn is_copy_of(value: &Expr, is_it: impl Fn(&Expr) -> bool) -> bool {
    matches!(value, Expr::Method { on, name, args } if name == "clone" && args.is_empty() && is_it(on))
}

/// Whether a value is `maybe.as_ref().unwrap_or_else(...)`, which stops if there is nothing.
fn is_part(value: &Expr) -> bool {
    let Expr::Method { on, name, args } = value else { return false };
    let stops = |each: &Expr| {
        matches!(each, Expr::Closure { value, .. }
            if matches!(**value, Expr::Help { helper: Helper::Nothing, .. }))
    };
    name == "unwrap_or_else"
        && matches!(args.as_slice(), [each] if stops(each))
        && matches!(&**on, Expr::Method { name, .. } if name == "as_ref")
}

/// The same for the thing with this name.
fn is_part_of(value: &Expr, name: &str) -> bool {
    let Expr::Method { on: maybe, .. } = value else { return false };
    let Expr::Method { on, .. } = &**maybe else { return false };
    is_part(value) && matches!(&**on, Expr::Name(on) if on == name)
}

/// The stop in a copy of such a part.
fn stop_of(copy: &Expr) -> Option<&Expr> {
    let Expr::Method { on, .. } = copy else { return None };
    let Expr::Method { args, .. } = &**on else { return None };
    args.first()
}
