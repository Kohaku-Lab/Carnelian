//! Braces that end nothing, and a name for a place that the next line uses at once.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, times, values_in};

/// Leaves both out in these lines.
pub fn last_blocks(lines: &mut Vec<Stmt>) {
    each_block(lines, &mut |lines| {
        (1..lines.len()).rev().for_each(|at| right_there(lines, at));

        // A block at the end of another one ends together with it.
        while let Some(StmtKind::Value(Expr::Block { body, value, .. })) =
            lines.last_mut().map(|line| &mut line.kind)
        {
            if !matches!(**value, Expr::Unit) {
                break;
            }
            let mut inner = std::mem::take(body);
            lines.pop();
            lines.append(&mut inner);
        }
    });
}

/// `counts.change(...)` for `let table = &mut counts; table.change(...)`.
fn right_there(lines: &mut Vec<Stmt>, at: usize) {
    let StmtKind::Let { mutable: false, name, value: Some(Expr::BorrowMut(place)), .. } =
        &lines[at - 1].kind
    else {
        return;
    };
    if !matches!(**place, Expr::Name(_)) || times(&lines[at..], name) != 1 {
        return;
    }

    let (name, place) = (name.clone(), place.clone());
    let mut is_there = false;
    for value in lines[at].kind.values_mut() {
        values_in(value, &mut |one| {
            if let Expr::Method { on, .. } = one {
                if matches!(&**on, Expr::Name(one) if *one == name) {
                    *on = place.clone();
                    is_there = true;
                }
            }
        });
    }

    if is_there {
        lines.remove(at - 1);
    }
}
