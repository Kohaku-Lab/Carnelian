//! What a function gives at its end stands there by itself, without the word `return`.

use std::collections::HashSet;

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::{each_value, given, opens_own};

/// Leaves the word out where nothing comes behind it, also in the functions inside of this one.
pub fn last(lines: &mut Vec<Stmt>) {
    each_value(lines, &mut |value| {
        if let Expr::Function { body, .. } = value {
            let own = given(body);
            at_end(body, &own);
        }
    });

    let own = given(lines);
    at_end(lines, &own);
}

/// The same for one function, with the names that its lines give.
fn at_end(lines: &mut Vec<Stmt>, own: &HashSet<String>) {
    let Some(end) = lines.last_mut() else { return };
    match &mut end.kind {
        StmtKind::Return(None | Some(Expr::Unit)) => {
            lines.pop();
        }

        // What it keeps open would last longer than the variables here.
        StmtKind::Return(Some(value)) if !opens_own(value, own) => {
            end.kind = StmtKind::Last(value.clone());
            at_end(lines, own);
        }

        // A block at the end of another one is the same as its lines.
        StmtKind::Last(Expr::Block { body, value, at }) => {
            let mut inner = std::mem::take(body);
            let span = at.unwrap_or(end.span);
            inner.push(Stmt { kind: StmtKind::Last((**value).clone()), span });
            lines.pop();
            lines.append(&mut inner);
            at_end(lines, own);
        }

        StmtKind::If { body, otherwise, .. } if !otherwise.is_empty() => {
            at_end(body, own);
            at_end(otherwise, own);
        }
        StmtKind::Match { takes: None, arms, .. } => {
            for arm in arms {
                at_end(&mut arm.body, own);
            }
        }
        _ => {}
    }
}
