//! Collecting variable uses in one expression, and finding which same-line uses are safe to move.

use std::collections::HashSet;

use crate::lower::plan::uses::{place, Latest};
use crate::program::{Each, Expr, ExprKind, Stmt, StmtKind, VarId};

/// Collects every local variable use in `value`, with its address and whether it may run more than once.
pub fn collect(value: &Expr, is_again: bool, found: &mut Vec<(VarId, usize, bool)>) {
    if let ExprKind::Local(var) = value.kind {
        found.push((var, place(value), is_again));
        return;
    }

    match &value.kind {
        ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
            collect_each(&one.each, &[&one.element], is_again, found);
        }
        ExprKind::DictComprehension(one) => {
            collect_each(&one.each, &[&one.key, &one.value], is_again, found);
        }
        ExprKind::Test(one) => collect_each(&one.each, &[&one.condition], is_again, found),

        ExprKind::Sort(one) | ExprKind::Sorted(one) => {
            collect(&one.list, is_again, found);
            one.reverse.iter().for_each(|arg| collect(arg, is_again, found));
            one.key.iter().for_each(|key| collect(&key.value, true, found));
        }

        ExprKind::Handled { call, .. } => {
            collect(call, is_again, found);
            for child in value.children() {
                if !std::ptr::eq(&**call, child) {
                    collect(child, true, found);
                }
            }
        }
        _ => value.children().into_iter().for_each(|child| collect(child, is_again, found)),
    }
}

/// Collects uses inside a comprehension or generator test: the outermost source runs once.
fn collect_each(
    each: &Each,
    body: &[&Expr],
    is_again: bool,
    found: &mut Vec<(VarId, usize, bool)>,
) {
    each.source.values().into_iter().for_each(|arg| collect(arg, is_again, found));
    each.conditions.iter().for_each(|cond| collect(cond, true, found));
    match &each.next {
        Some(inner) => collect_each(inner, body, true, found),
        None => body.iter().for_each(|one| collect(one, true, found)),
    }
}

/// Addresses of uses of `var` in `line` that are last on their path and have no live borrow across them.
pub fn safe_last_in_line(line: &Stmt, var: VarId) -> Vec<usize> {
    let mut out = Vec::new();
    match &line.kind {
        StmtKind::Put { place: target, value } => {
            if !target.vars().contains(&var) {
                last_in_expr(value, var, &mut out);
            }
        }

        StmtKind::Match { subject, arms } => {
            let in_guard = arms
                .iter()
                .any(|arm| arm.guard.as_ref().is_some_and(|guard| guard.vars().contains(&var)));
            if !in_guard {
                last_in_expr(subject, var, &mut out);
            }
        }
        _ => last_in_siblings(&line.values(), false, var, &mut out),
    }
    out
}

/// Finds safe last-use addresses of `var` inside `expr`.
fn last_in_expr(expr: &Expr, var: VarId, out: &mut Vec<usize>) {
    if let ExprKind::Local(one) = expr.kind {
        if one == var {
            out.push(place(expr));
        }
        return;
    }

    match &expr.kind {
        ExprKind::Choice { condition, yes, no } => {
            if yes.vars().contains(&var) || no.vars().contains(&var) {
                last_in_expr(yes, var, out);
                last_in_expr(no, var, out);
            } else {
                last_in_expr(condition, var, out);
            }
        }

        ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
            last_in_each(&one.each, &[&one.element], var, out);
        }
        ExprKind::DictComprehension(one) => {
            last_in_each(&one.each, &[&one.key, &one.value], var, out);
        }
        ExprKind::Test(one) => last_in_each(&one.each, &[&one.condition], var, out),

        ExprKind::Sort(one) | ExprKind::Sorted(one) => {
            let in_key = one.key.as_ref().is_some_and(|key| key.value.vars().contains(&var));
            if !in_key {
                let mut parts = vec![&one.list];
                parts.extend(one.reverse.iter());
                last_in_siblings(&parts, false, var, out);
            }
        }

        ExprKind::Handled { call, .. } => {
            let in_other = expr
                .children()
                .into_iter()
                .any(|child| !std::ptr::eq(&**call, child) && child.vars().contains(&var));
            if !in_other {
                last_in_expr(call, var, out);
            }
        }
        ExprKind::Closure(_) => {}

        ExprKind::Contains { of, item } => last_in_siblings(&[of, item], false, var, out),
        _ => last_in_siblings(&expr.children(), owns_children(expr), var, out),
    }
}

/// Only the outermost source of a comprehension can move `var`, and only if nothing inside uses `var`.
fn last_in_each(each: &Each, body: &[&Expr], var: VarId, out: &mut Vec<usize>) {
    let used_in_body = each.conditions.iter().any(|cond| cond.vars().contains(&var))
        || each.next.as_ref().is_some_and(|inner| each_uses(inner, var))
        || body.iter().any(|one| one.vars().contains(&var));
    if !used_in_body {
        last_in_siblings(&each.source.values(), false, var, out);
    }
}

/// Whether any part of `each` mentions `var`.
fn each_uses(each: &Each, var: VarId) -> bool {
    each.source.values().iter().any(|arg| arg.vars().contains(&var))
        || each.conditions.iter().any(|cond| cond.vars().contains(&var))
        || each.next.as_ref().is_some_and(|inner| each_uses(inner, var))
}

/// Finds safe last-use addresses of `var` in left-to-right siblings.
fn last_in_siblings(siblings: &[&Expr], all_owned: bool, var: VarId, out: &mut Vec<usize>) {
    let Some(last) = siblings.iter().rposition(|one| one.vars().contains(&var)) else {
        return;
    };

    if !all_owned {
        let safe = siblings[..last]
            .iter()
            .filter(|one| one.vars().contains(&var))
            .all(|one| is_borrow_free(one));
        if !safe {
            return;
        }
    }
    last_in_expr(siblings[last], var, out);
}

/// Whether `expr` owns every child independently so no earlier child borrows across a later one.
fn owns_children(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::List(_)
            | ExprKind::Set(_)
            | ExprKind::Dict(_)
            | ExprKind::Tuple(_)
            | ExprKind::Make { .. }
            | ExprKind::Fields { .. }
            | ExprKind::Variant { .. }
    )
}

/// Whether evaluating `expr` leaves no reference alive after it completes.
fn is_borrow_free(expr: &Expr) -> bool {
    if expr.ty.is_plain() {
        return true;
    }
    if expr.ty.foreign().is_some_and(|one| one.borrows) || expr.lends().is_some() {
        return false;
    }

    owns_children(expr)
        || matches!(
            expr.kind,
            ExprKind::Call { .. }
                | ExprKind::CallStatic(_)
                | ExprKind::CallMethod { .. }
                | ExprKind::Format(_)
                | ExprKind::Join { .. }
        )
}

/// Merges `latest` maps produced by mutually exclusive branches starting from `before`.
pub fn merge_branches(before: &Latest, branches: &[Latest]) -> Latest {
    let mut keys = HashSet::new();
    keys.extend(before.keys().copied());
    for one in branches {
        keys.extend(one.keys().copied());
    }

    let mut merged = Latest::new();
    for var in keys {
        let prior = before.get(&var);
        if branches.iter().all(|one| one.get(&var) == prior) {
            if let Some(entry) = prior {
                merged.insert(var, entry.clone());
            }
            continue;
        }

        let prior_ats: HashSet<usize> =
            prior.and_then(|one| one.as_ref()).into_iter().flatten().copied().collect();
        let mut fresh = Vec::new();

        for one in branches {
            for at in one.get(&var).and_then(|v| v.as_ref()).into_iter().flatten() {
                if !prior_ats.contains(at) && !fresh.contains(at) {
                    fresh.push(*at);
                }
            }
        }
        merged.insert(var, (!fresh.is_empty()).then_some(fresh));
    }
    merged
}

/// Whether something may leave a line before its end, or whether it has more lines in it.
pub fn may_leave(line: &Stmt) -> bool {
    let is_plain = matches!(
        line.kind,
        StmtKind::Set { .. } | StmtKind::Put { .. } | StmtKind::Value(_) | StmtKind::Unpack { .. }
    );

    let mut leaves = !is_plain;
    for value in line.values() {
        value.walk(&mut |one| {
            leaves |= matches!(
                one.kind,
                ExprKind::Handled { .. } | ExprKind::Leave(..) | ExprKind::Closure(_)
            );
        });
    }
    leaves
}
