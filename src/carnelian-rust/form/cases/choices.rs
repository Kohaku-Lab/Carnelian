//! A variable that gets one of two values, as one line.

use crate::form::inline::holds;
use crate::form::rust::{Expr, Sign, Stmt, StmtKind};
use crate::program::Logic;

/// `let one; if on { one = yes } else { one = no }` with the value behind the name.
pub fn choices(lines: &mut Vec<Stmt>) {
    for line in lines.iter_mut() {
        line.kind.values_mut().into_iter().for_each(inside);
        line.kind.blocks_mut().into_iter().for_each(choices);
    }

    let mut at = 1;
    while at < lines.len() {
        let StmtKind::Let { mutable: false, name, ty, value: None } = &lines[at - 1].kind else {
            at += 1;
            continue;
        };
        let Some(value) = chosen(name, &lines[at].kind) else {
            at += 1;
            continue;
        };

        let (name, ty) = (name.clone(), ty.clone());
        lines[at - 1].kind = StmtKind::Let { mutable: false, name, ty, value: Some(value) };
        lines.remove(at);
    }
}

/// Such lines in a value.
fn inside(value: &mut Expr) {
    if let Some(lines) = value.lines_mut() {
        choices(lines);
    }
    value.all_parts_mut().into_iter().for_each(inside);
}

/// The value that a line gives to a variable on both of its ways.
fn chosen(name: &str, line: &StmtKind) -> Option<Expr> {
    let StmtKind::If { condition, body, otherwise } = line else { return None };
    let (yes, no) = (given(name, body)?, given(name, otherwise)?);

    // `and` and `or` give the answer to the first question where the second is not asked.
    let short = |logic: Logic, right: &Expr| Expr::Binary {
        sign: Sign::Logic(logic),
        left: Box::new(condition.clone()),
        right: Box::new(right.clone()),
    };
    if is_same(&no, condition) {
        return Some(short(Logic::And, &yes));
    }
    if is_same(&yes, condition) {
        return Some(short(Logic::Or, &no));
    }

    let (condition, yes, no) = (Box::new(condition.clone()), Box::new(yes), Box::new(no));
    Some(Expr::Choose { condition, yes, no })
}

/// Whether a value is the answer to a question that is in a variable.
fn is_same(value: &Expr, condition: &Expr) -> bool {
    matches!((value, condition), (Expr::Name(one), Expr::Name(other)) if one == other)
}

/// What these lines give to a variable at their end, and do nothing else with it.
fn given(name: &str, lines: &[Stmt]) -> Option<Expr> {
    let (last, before) = lines.split_last()?;
    let StmtKind::Assign { place: Expr::Name(place), value } = &last.kind else { return None };
    if place != name || before.iter().any(|line| line.says(name)) {
        return None;
    }

    match before {
        [] => Some(value.clone()),
        // What is still open at the end of a block would last longer than what it leads to.
        _ if holds(value) => None,
        _ => {
            let (body, at) = (before.to_vec(), Some(last.span));
            Some(Expr::Block { body, value: Box::new(value.clone()), at })
        }
    }
}
