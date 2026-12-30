//! Where a name stands in a value, and what is worked out before it.

use crate::form::rust::{Expr, StmtKind};

/// Whether a line uses a name in one of its values, on every way through them.
pub fn finds(line: &StmtKind, name: &str) -> bool {
    line.values().into_iter().any(|value| find(value, name, &mut Vec::new()))
}

/// Goes to a name in a value, and notes what is worked out before it.
pub fn find<'a>(value: &'a Expr, name: &str, before: &mut Vec<&'a Expr>) -> bool {
    if matches!(value, Expr::Name(one) if one == name) {
        return true;
    }
    if first_half(value).is_some_and(|first| find(first, name, before)) {
        return true;
    }

    let Some(parts) = value.parts() else {
        before.push(value);
        return false;
    };
    let count = before.len();
    for part in parts {
        if find(part, name, before) {
            return true;
        }
    }

    before.truncate(count);
    before.push(value);
    false
}

/// What is always worked out of a value that may leave out the rest: the left side of `and`, and what a choice
/// asks.
fn first_half(value: &Expr) -> Option<&Expr> {
    match value {
        Expr::Binary { sign, left, .. } if sign.may_stop_early() => Some(left),
        Expr::Choose { condition, .. } => Some(condition),
        _ => None,
    }
}
