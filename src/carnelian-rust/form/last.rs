//! What a function gives at its end stands there by itself, without the word `return`.

use crate::form::rust::{Expr, Stmt, StmtKind};

/// Leaves the word out where nothing comes behind it.
pub fn last(lines: &mut Vec<Stmt>) {
    closures(lines);
    tail(lines);
}

/// The return at the end of a function, including either side of a final choice.
fn tail(lines: &mut Vec<Stmt>) {
    let Some(end) = lines.last_mut() else { return };
    match &mut end.kind {
        StmtKind::Return(None | Some(Expr::Unit)) => {
            lines.pop();
        }

        // What it keeps open would last longer than the variables here.
        StmtKind::Return(Some(value)) if !keeps_guard(value) => {
            end.kind = StmtKind::Last(value.clone());
        }
        StmtKind::If { body, otherwise, .. } if !otherwise.is_empty() => {
            tail(body);
            tail(otherwise);
        }
        _ => {}
    }
}

/// A borrow guard in a final expression would outlive the locals it refers to.
fn keeps_guard(value: &Expr) -> bool {
    match value {
        Expr::Closure { .. } | Expr::Function { .. } => false,
        Expr::Method { name, .. } if matches!(name.as_str(), "borrow" | "borrow_mut") => true,
        Expr::Choose { condition, yes, no } => {
            keeps_guard(condition) || keeps_guard(yes) || keeps_guard(no)
        }
        Expr::Block { value, .. } => keeps_guard(value),
        _ => value.parts().is_none_or(|parts| parts.into_iter().any(keeps_guard)),
    }
}

/// Each nested function has a final expression of its own.
fn closures(lines: &mut [Stmt]) {
    for line in lines {
        for below in line.kind.blocks_mut() {
            closures(below);
        }
        line.kind.values_mut().into_iter().for_each(inside);
    }
}

/// The functions inside an expression.
fn inside(value: &mut Expr) {
    if let Expr::Function { body, .. } = value {
        last(body);
    } else if let Some(lines) = value.lines_mut() {
        closures(lines);
    }
    value.all_parts_mut().into_iter().for_each(inside);
}
