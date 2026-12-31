//! Braces that end nothing, a case that nothing is done for, and a name for what the next line uses at once.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, each_value, times, values_in};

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

/// `if let Some(one) = value { ... }` for a `match` that does nothing for `None`.
pub fn one_case(line: &mut Stmt) {
    let StmtKind::Match { takes: None, subject, arms, at } = &mut line.kind else { return };
    let [one, other] = arms.as_mut_slice() else { return };
    let (some, none) = if one.pattern == "None" { (other, one) } else { (one, other) };

    let is_nothing = none.pattern == "None" && none.body.is_empty() && none.guard.is_none();
    let is_here = at.is_none() || matches!(subject, Expr::Name(_));
    let Some(name) = some.pattern.strip_prefix("Some(").and_then(|name| name.strip_suffix(')'))
    else {
        return;
    };
    if !is_nothing || !is_here || some.guard.is_some() {
        return;
    }

    let value = Box::new(subject.clone());
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let condition = match name.chars().all(is_word) && name != "_" {
        true => Expr::IsSome { name: name.to_owned(), value },
        false => Expr::IsLet { pattern: some.pattern.clone(), value },
    };
    let body = std::mem::take(&mut some.body);
    line.kind = StmtKind::If { condition, body, otherwise: Vec::new() };
}

/// `text.to_owned()` for `let one = &text.to_owned(); one.to_owned()`.
pub fn copied_once(lines: &mut Vec<Stmt>) {
    for at in (1..lines.len()).rev() {
        let StmtKind::Let { mutable: false, name, value: Some(Expr::Borrow(copy)), .. } =
            &lines[at - 1].kind
        else {
            continue;
        };
        let Some(Expr::Name(text)) = owned_of(copy) else { continue };
        let (name, text) = (name.clone(), text.clone());
        if times(&lines[at..], &name) != 1 || lines[at].says(&text) {
            continue;
        }

        let mut is_there = false;
        each_value(&mut lines[at..=at], &mut |value| {
            if matches!(owned_of(value), Some(Expr::Name(one)) if *one == name) {
                *value = Expr::Name(text.clone()).method("to_owned", vec![]);
                is_there = true;
            }
        });
        if is_there {
            lines.remove(at - 1);
        }
    }
}

/// What a text is copied from.
fn owned_of(value: &Expr) -> Option<&Expr> {
    match value {
        Expr::Method { on, name, args } if name == "to_owned" && args.is_empty() => Some(on),
        _ => None,
    }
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
