//! What a loop asks first, in its head.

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
    let is_end = |lines: &[Stmt]| match lines {
        [Stmt { kind: StmtKind::Break, .. }] => true,
        [Stmt { kind: StmtKind::Value(Expr::Leave { label: to, value: None, .. }), .. }] => {
            label.as_ref() == Some(to)
        }
        _ => false,
    };

    let asked = match body.first().map(|line| &line.kind) {
        Some(StmtKind::LetSome { name, value, otherwise }) if is_end(otherwise) => {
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

    let is_next = matches!(&**value, Expr::Method { on, name: next, args }
        if next == "next" && args.is_empty() && matches!(&**on, Expr::Name(walk) if walk == name));
    let is_said = body.iter().chain(&lines[at + 1..]).any(|line| line.says(name));
    if !is_next || is_said {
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
