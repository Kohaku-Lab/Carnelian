//! What a loop asks first, in its head.

use crate::form::inline::holds;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Writes the loops in these lines with what they ask in their heads.
pub fn heads(lines: &mut Vec<Stmt>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(heads);
        line.kind.values_mut().into_iter().for_each(inside);
        asks(&mut line.kind);
    }
    (1..lines.len()).rev().for_each(|at| gives(lines, at));
}

/// The loops in the lines of a value.
fn inside(value: &mut Expr) {
    if let Some(lines) = value.lines_mut() {
        heads(lines);
    }
    value.all_parts_mut().into_iter().for_each(inside);
}

/// `loop { let Some(one) = next else { break }; ... }` and `loop { if !on { break } ... }` with a `while`.
fn asks(line: &mut StmtKind) {
    let StmtKind::While { label, condition: condition @ None, body } = line else { return };
    let is_end = |lines: &[Stmt]| is_end(label.as_deref(), lines);

    let asked = match body.first().map(|line| &line.kind) {
        // What it looks into would stay open for the whole round.
        Some(StmtKind::LetSome { name, value, otherwise })
            if is_end(otherwise) && !holds(value) =>
        {
            Expr::IsSome { name: name.clone(), value: Box::new(value.clone()) }
        }

        Some(StmtKind::If { condition, body, otherwise })
            if is_end(body) && otherwise.is_empty() =>
        {
            match condition {
                Expr::Not(one) => (**one).clone(),
                one => Expr::Not(Box::new(one.clone())),
            }
        }
        _ => return,
    };

    body.remove(0);
    *condition = Some(asked);
}

/// Whether these lines only go behind the loop with this label.
pub fn is_end(label: Option<&str>, lines: &[Stmt]) -> bool {
    match lines {
        [Stmt { kind: StmtKind::Break, .. }] => true,
        [Stmt { kind: StmtKind::Value(Expr::Leave { label: to, value: None, .. }), .. }] => {
            label == Some(to)
        }
        _ => false,
    }
}

/// `let mut walk = all; while let Some(one) = walk.next() { ... }` with a `for`.
fn gives(lines: &mut Vec<Stmt>, at: usize) {
    let StmtKind::Let { mutable: true, name, value: Some(all), .. } = &lines[at - 1].kind else {
        return;
    };
    let StmtKind::While { label, condition: Some(Expr::IsSome { name: one, value }), body } =
        &lines[at].kind
    else {
        return;
    };

    let is_walk = |one: &Expr| match one {
        Expr::BorrowMut(one) => matches!(&**one, Expr::Name(walk) if walk == name),
        one => matches!(one, Expr::Name(walk) if walk == name),
    };

    let is_next = match &**value {
        Expr::Method { on, name, args } => name == "next" && args.is_empty() && is_walk(on),
        Expr::Written(parts) => {
            matches!(parts.as_slice(), [Err(on), Ok(next)] if next == ".next()" && is_walk(on))
        }
        _ => false,
    };
    let is_said = body.iter().chain(&lines[at + 1..]).any(|line| line.says(name));
    if !is_next || is_said || holds(all) {
        return;
    }

    let kind = StmtKind::For {
        label: label.clone(),
        pattern: one.clone(),
        source: all.clone(),
        body: body.clone(),
    };
    lines[at].kind = kind;
    lines.remove(at - 1);
}
