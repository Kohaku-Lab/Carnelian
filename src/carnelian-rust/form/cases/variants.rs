//! An arm can name the value inside a union where its first line reads just that value.

use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};

/// A union subject whose position never needs to be worked out again.
fn local(one: &Expr) -> Option<&str> {
    let of = if let Expr::Borrow(of) = one { &**of } else { one };
    if let Expr::Name(name) = of {
        Some(name)
    } else {
        None
    }
}

/// The variant read in the first line, possibly with a copy of a small value.
fn part<'a>(lines: &'a mut [Stmt], name: &str) -> Option<(&'a mut Expr, String)> {
    let StmtKind::Let { value: Some(value), .. } = &mut lines.first_mut()?.kind else {
        return None;
    };
    let read = if let Expr::Deref(of) = value { &mut **of } else { value };
    let Expr::Payload { value, variant } = read else { return None };
    if local(value)? != name {
        return None;
    }
    let tag = variant.clone();
    Some((read, tag))
}

/// The name of a part in a pattern and in the lines of the arm.
fn bind(read: &mut Expr, variant: &str, plain: &mut Plain) -> String {
    let name = plain.names.fresh("part");
    *read = Expr::name(&name);
    format!("{variant}({name})")
}

/// Gets the payload in a pattern that already selected its variant.
pub(super) fn join(lines: &mut Vec<Stmt>, plain: &mut Plain) {
    for line in lines.iter_mut() {
        let StmtKind::Match { subject, arms, takes: None, .. } = &mut line.kind else { continue };
        let Some(name) = local(subject) else { continue };
        for arm in arms {
            let Some(tag) = arm.pattern.strip_suffix("(_)") else { continue };
            let Some((read, variant)) = part(&mut arm.body, name) else { continue };
            if variant == tag && arm.guard.is_none() {
                arm.pattern = bind(read, tag, plain);
            }
        }
    }

    let Some(at) = lines.iter().rposition(|one| matches!(one.kind, StmtKind::If { .. })) else {
        return;
    };
    if let Some(kind) = pair(&mut lines[at..], plain) {
        lines[at].kind = kind;
        lines.truncate(at + 1);
    }
}

/// A test on a union of exactly two types, with a return on each path.
fn pair(lines: &mut [Stmt], plain: &mut Plain) -> Option<StmtKind> {
    let [first, behind @ ..] = lines else { return None };
    let StmtKind::If { condition: Expr::Matches { value, pattern }, body, otherwise } =
        &mut first.kind
    else {
        return None;
    };
    let returns = |block: &[Stmt]| matches!(block.last()?.kind, StmtKind::Return(_)).then_some(());
    returns(body)?;
    returns(behind)?;
    if !otherwise.is_empty() {
        return None;
    }

    let name = local(value)?;
    let slot = plain.body.slots.iter().enumerate().find(|(at, _)| plain.names.of(*at) == name)?.1;
    let (left, a) = part(body, name)?;
    let (right, b) = part(behind, name)?;
    if slot.ty.union()?.members.len() != 2 || a == b || pattern.strip_suffix("(..)")? != a {
        return None;
    }

    let a = bind(left, &a, plain);
    let b = bind(right, &b, plain);
    let subject = Expr::name(name).borrow();
    let arms = vec![
        Arm { pattern: a, guard: None, body: std::mem::take(body) },
        Arm { pattern: b, guard: None, body: behind.to_vec() },
    ];
    Some(StmtKind::Match { takes: None, subject, arms, at: None })
}
