//! An option tested and then opened, with a name for the part that was found.

use std::collections::HashSet;

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// The tests within one function, before any of its names can stand for two things.
pub fn narrow(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, plain: &mut Plain) {
    for line in lines.iter_mut() {
        for body in line.kind.blocks_mut() {
            narrow(body, temporary, plain);
        }
        for value in line.kind.values_mut() {
            value.change_lines(|body| narrow(body, temporary, plain));
        }
    }

    super::variants::join(lines, plain);
    let mut at = 0;
    while at < lines.len() {
        if let Some(count) = field(&mut lines[at..], temporary) {
            lines.drain(at + 1..at + 1 + count);
        }

        if let Some(count) = choice(&mut lines[at..], temporary, plain) {
            lines.drain(at..at + count);
        }
        let (line, behind) = lines[at..].split_first_mut().unwrap();
        match &mut line.kind {
            StmtKind::If { condition, body, otherwise } => {
                if let Some(kind) = branch(condition, body, otherwise, behind, plain) {
                    line.kind = kind;
                }
            }

            StmtKind::While { condition: Some(condition), body, .. } => {
                if let Some((true, Expr::Name(name))) = tested(condition) {
                    if let Some((name, value)) = binding(name, body, plain) {
                        *condition = Expr::IsSome { name, value: Box::new(value) };
                    }
                }
            }
            _ => (),
        }
        at += 1;
    }
}

/// A choice where a temporary holds only the answer to the test.
fn choice(lines: &mut [Stmt], temporary: &HashSet<String>, plain: &mut Plain) -> Option<usize> {
    let (test, tail) = lines.split_first_mut()?;
    let StmtKind::Let { name, value: Some(check), mutable: false, .. } = &test.kind else {
        return None;
    };
    if !temporary.contains(name) {
        return None;
    }

    let (positive, Expr::Name(of)) = tested(check)? else { return None };
    let first = tail.first_mut()?;
    let StmtKind::Let { value: Some(Expr::Choose { condition, yes, no }), .. } = &mut first.kind
    else {
        return None;
    };
    if !matches!(&**condition, Expr::Name(n) if n == name) {
        return None;
    }

    let chosen = if positive { &mut **yes } else { &mut **no };
    let Expr::Block { body, .. } = chosen else { return None };
    let (name, value) = binding(of, body, plain)?;
    if !positive {
        std::mem::swap(yes, no);
    }
    **condition = Expr::IsSome { name, value: Box::new(value) };
    Some(1)
}

/// The receiver of a question about an option, and which answer means that something is there.
pub(super) fn tested(condition: &Expr) -> Option<(bool, &Expr)> {
    match condition {
        Expr::Written(parts) => match parts.as_slice() {
            [Err(on), Ok(tail)] if tail == ".is_some()" => Some((true, on)),
            [Err(on), Ok(tail)] if tail == ".is_none()" => Some((false, on)),
            _ => None,
        },
        Expr::Method { on, name, args } if args.is_empty() && name == "is_some" => Some((true, on)),
        Expr::Not(part) => tested(part).map(|(yes, on)| (!yes, on)),
        _ => None,
    }
}

/// A test about a local name can introduce a binding in one branch or beyond an early exit.
fn branch(
    condition: &mut Expr,
    body: &mut Vec<Stmt>,
    otherwise: &mut Vec<Stmt>,
    behind: &mut [Stmt],
    plain: &mut Plain,
) -> Option<StmtKind> {
    let (positive, Expr::Name(of)) = tested(condition)? else { return None };
    if !positive && otherwise.is_empty() && leaves(body) {
        let (name, value) = binding(of, behind, plain)?;
        return Some(StmtKind::LetSome { name, value, otherwise: std::mem::take(body) });
    }

    let found = if positive { &mut *body } else { &mut *otherwise };
    let (name, value) = binding(of, found, plain)?;
    if !positive {
        std::mem::swap(body, otherwise);
    }
    *condition = Expr::IsSome { name, value: Box::new(value) };
    None
}

/// The lines behind this branch always know that the other answer was given.
fn leaves(lines: &[Stmt]) -> bool {
    matches!(
        lines.last().map(|line| &line.kind),
        Some(
            StmtKind::Return(_)
                | StmtKind::Break
                | StmtKind::Continue
                | StmtKind::ContinueAt(_)
                | StmtKind::Value(Expr::Leave { .. })
        )
    )
}

/// Use the part of a local option until the name can change. A loop may rebind it at the end.
fn binding(of: &str, lines: &mut [Stmt], plain: &mut Plain) -> Option<(String, Expr)> {
    let mut part = None;
    for line in lines {
        let value = match &mut line.kind {
            StmtKind::Let { value: Some(one), .. }
            | StmtKind::Return(Some(one))
            | StmtKind::Value(one) => one,
            StmtKind::Assign { place, value } if !matches!(&*place, Expr::Name(name) if name == of) => {
                value
            }
            _ => break,
        };

        if !replace(value, of, &mut part, plain) {
            break;
        }
    }
    part
}

/// Only a direct read, never an opening inside a closure or across another branch.
fn replace(
    value: &mut Expr,
    of: &str,
    part: &mut Option<(String, Expr)>,
    plain: &mut Plain,
) -> bool {
    if let Some((Expr::Name(name), borrowed)) = opened(value) {
        if name == of {
            let (name, _) = part.get_or_insert_with(|| {
                let source = Expr::name(of);
                let source = if borrowed { source.method("as_ref", vec![]) } else { source };
                (plain.names.fresh("found"), source)
            });
            *value = Expr::name(name);
        }
        return true;
    }

    value.parts().is_some()
        && !matches!(value, Expr::Name(name) if name == of)
        && value.all_parts_mut().into_iter().all(|inner| replace(inner, of, part, plain))
}

/// The option and whether its part is taken by reference.
fn opened(value: &Expr) -> Option<(&Expr, bool)> {
    let Expr::Method { on, name, args } = value else { return None };
    let [Expr::Closure { value, .. }] = args.as_slice() else { return None };
    if name != "unwrap_or_else" || !matches!(**value, Expr::Help { helper: Helper::Nothing, .. }) {
        return None;
    }
    match &**on {
        Expr::Method { on, name, args } if name == "as_ref" && args.is_empty() => Some((on, true)),
        one => Some((one, false)),
    }
}

/// `let x = value.borrow()` at the beginning of both the test and its successful branch.
fn borrow(line: &Stmt) -> Option<(&str, &str)> {
    let StmtKind::Let { name, value: Some(Expr::Method { on, name: call, args }), .. } = &line.kind
    else {
        return None;
    };
    let Expr::Name(source) = &**on else { return None };
    (call == "borrow" && args.is_empty()).then_some((name, source))
}

/// The other path cannot observe a borrow, even when the successful path holds it until its end.
fn quiet(lines: &[Stmt]) -> bool {
    match lines {
        [] => true,
        [Stmt { kind: StmtKind::Return(Some(value)), .. }] => match value {
            Expr::Name(_) | Expr::Int(_) | Expr::Bool(_) => true,
            Expr::Method { on, name, .. } => name == "to_owned" && matches!(**on, Expr::Text(_)),
            _ => false,
        },
        _ => false,
    }
}

/// A field can keep its *second* borrow only if the successful path opens it immediately.
fn field(lines: &mut [Stmt], temporary: &HashSet<String>) -> Option<usize> {
    let [open, test, close, branch, behind @ ..] = lines else { return None };
    let (guard, _) = borrow(open)?;
    let StmtKind::Let { name, value: Some(check), .. } = &test.kind else { return None };
    let (positive, field @ Expr::Borrow(_)) = tested(check)? else { return None };
    let StmtKind::Value(Expr::Call { function, args }) = &close.kind else { return None };
    if function != "drop"
        || !matches!(args.as_slice(), [Expr::Name(x)] if x == guard)
        || !temporary.contains(name)
    {
        return None;
    }

    let StmtKind::If { condition, body, otherwise } = &mut branch.kind else { return None };
    if !matches!(condition, Expr::Name(x) if x == name) {
        return None;
    }
    let early = !positive && otherwise.is_empty() && leaves(body);
    let other = if positive { &*otherwise } else { &*body };
    if !quiet(other) || (!early && !quiet(behind)) {
        return None;
    }

    let success = if early {
        &*behind
    } else if positive {
        &**body
    } else {
        &**otherwise
    };

    let name = field_binding(open, field, success)?;
    if early {
        let value = field.clone();
        behind[1].kind = StmtKind::LetSome { name, value, otherwise: std::mem::take(body) };
        return Some(4);
    }
    if !positive {
        std::mem::swap(body, otherwise);
    }
    body.drain(..2);
    *condition = Expr::IsSome { name, value: Box::new(field.clone()) };
    Some(2)
}

/// A branch that starts by reading this exact field through the same borrow.
fn field_binding(open: &Stmt, field: &Expr, success: &[Stmt]) -> Option<String> {
    let [again, take, ..] = success else { return None };
    if borrow(again) != borrow(open) {
        return None;
    }
    let StmtKind::Let { name, mutable: false, value: Some(read), .. } = &take.kind else {
        return None;
    };
    let (of, true) = opened(read)? else { return None };

    let (Expr::Borrow(left), Expr::Borrow(right)) = (of, field) else { return None };
    let (Expr::Field { of: a, name: x }, Expr::Field { of: b, name: y }) = (&**left, &**right)
    else {
        return None;
    };
    let (Expr::Name(a), Expr::Name(b)) = (&**a, &**b) else { return None };
    (a == b && x == y && a == borrow(open)?.0).then(|| name.clone())
}
