//! A chain of questions about one value, as a `match`.

use crate::form::inline::holds;
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};

/// Writes such a chain as a `match`, if there are at least two questions.
pub fn arms(line: &mut Stmt) {
    if either(line).is_some() {
        return;
    }
    let mut all = Vec::new();
    let mut subject = None;
    let mut rest = std::slice::from_ref(&*line);

    while let [Stmt { kind: StmtKind::If { condition, body, otherwise }, .. }] = rest {
        let Some((pattern, about)) = pattern(condition) else { break };
        let about = format!("{about:?}");
        if subject.get_or_insert_with(|| about.clone()) != &about {
            break;
        }
        all.push(Arm { pattern, guard: None, body: body.clone() });
        rest = otherwise;
    }
    if all.len() < 2 {
        return;
    }

    // Rust knows itself that there is no other case.
    let is_over = matches!(rest, [Stmt { kind: StmtKind::Value(Expr::Name(name)), .. }]
        if name == "unreachable!()");
    if !is_over {
        all.push(Arm { pattern: "_".to_owned(), guard: None, body: rest.to_vec() });
    }

    let StmtKind::If { condition, .. } = &line.kind else { return };
    let Some((_, about)) = pattern(condition) else { return };
    let subject = about.clone();
    line.kind = StmtKind::Match { takes: None, subject, arms: all, at: None };
}

/// The other arm of `None` must be `Some`, with no case left over.
fn either(line: &mut Stmt) -> Option<()> {
    let StmtKind::If { condition, body, otherwise } = &mut line.kind else { return None };
    let (false, Expr::Name(name)) = super::narrow::tested(condition)? else { return None };
    let [other] = otherwise.as_mut_slice() else { return None };
    let StmtKind::If { condition: next, body: some, otherwise: end } = &mut other.kind else {
        return None;
    };
    let Expr::IsSome { value, .. } = next else { return None };
    let of = if let Expr::Borrow(of) = &**value { &**of } else { &**value };
    if !matches!(of, Expr::Name(of) if of == name) {
        return None;
    }

    if !matches!(end.as_slice(), [Stmt { kind: StmtKind::Value(Expr::Name(n)), .. }] if n == "unreachable!()")
    {
        return None;
    }
    *condition = next.clone();
    std::mem::swap(body, some);
    *otherwise = std::mem::take(some);
    Some(())
}

/// The pattern that a question has, and what it is about.
fn pattern(condition: &Expr) -> Option<(String, &Expr)> {
    match condition {
        // It would stay open for all of the arms.
        Expr::Matches { value, .. } if holds(value) => None,
        Expr::IsLet { pattern, value } | Expr::Matches { value, pattern } => {
            Some((pattern.clone(), value))
        }
        Expr::IsSome { name, value } => Some((format!("Some({name})"), value)),
        _ => None,
    }
}
