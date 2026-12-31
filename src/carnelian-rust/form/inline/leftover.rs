//! What is left over once values stand where they are used: names that nobody says, and copies of what nobody
//! asks for again.

use std::collections::HashSet;

use crate::form::inline::values::does::{does, Does};
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Leaves both out in these lines. `temporary` are the names that no program says.
pub fn leftover(lines: &mut Vec<Stmt>, temporary: &HashSet<String>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| leftover(below, temporary));
        line.kind.values_mut().into_iter().for_each(|value| inside(value, temporary));
    }

    let mut at = 0;
    while at < lines.len() {
        if is_unread(lines, at, temporary) {
            lines.remove(at);
        } else if let Some(inner) = flat(&lines[at]) {
            lines.splice(at..=at, inner);
        } else {
            moves(lines, at, temporary);
            at += 1;
        }
    }
}

/// The lines in a value.
fn inside(value: &mut Expr, temporary: &HashSet<String>) {
    value.change_lines(|lines| leftover(lines, temporary));
    value.all_parts_mut().into_iter().for_each(|part| inside(part, temporary));
    if let Expr::Method { on, name, args } = value {
        if name == "iter" || name == "iter_mut" {
            if let Expr::Method { on: source, .. } = &mut **on {
                **source = std::mem::replace(&mut **source, Expr::Unit).receiver();
            }
        }
        if name == "to_vec" && args.is_empty() && matches!(**on, Expr::Items(_)) {
            *value = std::mem::replace(on, Expr::Unit);
        }
    }
}

/// The lines of a block that gives nothing and has no names, so that it ends nothing.
fn flat(line: &Stmt) -> Option<Vec<Stmt>> {
    let StmtKind::Value(Expr::Block { body, value, .. }) = &line.kind else { return None };
    let is_name = |line: &Stmt| {
        let is_let = matches!(line.kind, StmtKind::Let { .. } | StmtKind::LetSome { .. });
        is_let
            || matches!(
                line.kind,
                StmtKind::LetList { .. } | StmtKind::Match { takes: Some(_), .. }
            )
    };

    let is_plain = |line: &Stmt| {
        matches!(line.kind, StmtKind::For { .. } | StmtKind::While { .. } | StmtKind::If { .. })
            || matches!(line.kind, StmtKind::Value(_) | StmtKind::Assign { .. })
    };
    if body.iter().any(is_name) || !body.iter().all(is_plain) {
        return None;
    }

    let mut lines = body.clone();
    if !matches!(**value, Expr::Unit) {
        lines.push(Stmt { kind: StmtKind::Value((**value).clone()), span: line.span });
    }
    Some(lines)
}

/// Whether a line only names something that does nothing, for nobody.
fn is_unread(lines: &[Stmt], at: usize, temporary: &HashSet<String>) -> bool {
    let StmtKind::Let { name, value: Some(value), .. } = &lines[at].kind else { return false };
    let is_there = temporary.contains(name) && does(value) == Does::Nothing;
    is_there && !lines[at + 1..].iter().any(|line| line.says(name))
}

/// Hands a list over where it would be copied, and nobody asks for the first one any more.
fn moves(lines: &mut [Stmt], at: usize, temporary: &HashSet<String>) {
    let StmtKind::Let { name, ty: Some(ty), .. } = &lines[at].kind else { return };
    if !temporary.contains(name) || !ty.starts_with("Vec<") {
        return;
    }

    let name = name.clone();
    let says = |line: &Stmt| format!("{line:?}").matches(&format!("Name({name:?})")).count();
    let mut users = (at + 1..lines.len()).filter(|line| lines[*line].says(&name));
    let Some(user) = users.next_back() else { return };

    // What only fills the list leaves nothing that looks into it.
    let fills = |line: usize| matches!(lines[line].kind, StmtKind::For { .. } | StmtKind::Value(_));
    if !users.all(fills) {
        return;
    }

    let is_once = !matches!(lines[user].kind, StmtKind::While { .. });
    if is_once && says(&lines[user]) == 1 {
        for value in lines[user].kind.values_mut() {
            hand_over(value, &name);
        }
    }
}

/// `name` in place of `name.to_vec()`, on the way to which each value is worked out once.
fn hand_over(value: &mut Expr, name: &str) {
    let is_it = |one: &Expr| matches!(one, Expr::Name(one) if one == name);

    let is_copy = match &*value {
        Expr::Method { on, name: method, args } => {
            let is_list = is_it(on) || matches!(&**on, Expr::Borrow(inner) if is_it(inner));
            method == "to_vec" && args.is_empty() && is_list
        }
        Expr::Written(parts) => {
            matches!(parts.as_slice(), [Err(on), Ok(copy)] if copy == ".to_vec()" && is_it(on))
        }
        _ => false,
    };

    if is_copy {
        *value = Expr::name(name);
    } else if let Expr::Block { body, .. } = value {
        let is_plain =
            |line: &&mut Stmt| matches!(line.kind, StmtKind::Let { .. } | StmtKind::Value(_));
        for line in body.iter_mut().take_while(is_plain) {
            line.kind.values_mut().into_iter().for_each(|one| hand_over(one, name));
        }
    } else if value.parts().is_some() {
        value.all_parts_mut().into_iter().for_each(|part| hand_over(part, name));
    }
}
