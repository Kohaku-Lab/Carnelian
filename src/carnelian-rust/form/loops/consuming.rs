//! Short-circuit tests and reductions over a single walk.

use crate::form::inline::said_in;
use crate::form::loops::gathering::{gives_items, mentions, named, opposite, stays};
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// A flag that changes once, at the first item that ends the search.
pub(super) fn testing(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { name, mutable: true, value: Some(Expr::Bool(all)), .. } =
        &lines[at - 1].kind
    else {
        return false;
    };
    let StmtKind::Value(Expr::Labelled { label, body, end: None }) = &lines[at].kind else {
        return false;
    };
    let [walk] = body.as_slice() else { return false };
    let StmtKind::For { pattern, source, body, .. } = &walk.kind else { return false };
    let [test] = body.as_slice() else { return false };

    let StmtKind::If { condition, body, otherwise } = &test.kind else { return false };
    let [set, leave] = body.as_slice() else { return false };
    let changes = matches!(&set.kind, StmtKind::Assign { place, value: Expr::Bool(b) } if b != all && named(place, name));
    let leaves = matches!(&leave.kind, StmtKind::Value(Expr::Leave { label: to, value: None }) if to == label);
    if !changes || !leaves || !otherwise.is_empty() || !stays(condition) || !gives_items(source) {
        return false;
    }
    if [source, condition].iter().any(|part| mentions(part, name)) {
        return false;
    }

    let value = if *all { opposite(condition) } else { condition.clone() };
    let check = Expr::Closure { params: vec![pattern.clone()], value: Box::new(value) };
    let answer = source.clone().method(if *all { "all" } else { "any" }, vec![check]);
    let Some(mutable) = super::gathering::changes(&lines[at + 1..], name) else { return false };
    lines[at - 1].kind =
        StmtKind::Let { name: name.clone(), mutable, ty: Some("bool".into()), value: Some(answer) };
    lines.remove(at);
    true
}

/// A list named only as the next operation's input, nowhere else in this block.
pub(super) fn consume(
    lines: &mut [Stmt],
    name: &str,
    ty: &str,
    items: &Expr,
    slice: Option<&Expr>,
) -> bool {
    let Some((first, rest)) = lines.split_first_mut() else { return false };
    let mut expr = match &mut first.kind {
        StmtKind::Let { value: Some(expr), .. }
        | StmtKind::Return(Some(expr))
        | StmtKind::Value(expr) => expr,
        _ => return false,
    };
    if said_in(expr).get(name) != Some(&1) || rest.iter().any(|line| line.says(name)) {
        return false;
    }

    // No argument or condition may run before the walk.
    expr = match expr {
        Expr::Call { function, args } => {
            if function != "Ok" || args.len() != 1 {
                return false;
            }
            &mut args[0]
        }
        Expr::Format { args, .. } => {
            if args.len() != 1 {
                return false;
            }
            &mut args[0]
        }
        val @ Expr::Written(_) => val,
        _ => return false,
    };
    let Expr::Written(parts) = expr else { return false };
    match parts.as_slice() {
        [Err(list), Ok(join), Err(separator), Ok(_)] if join == ".join(" && named(list, name) => {
            let Some(slice) = slice else { return false };
            if !matches!(separator, Expr::Name(_) | Expr::Text(_)) {
                return false;
            }
            *expr = slice.clone().method("join", vec![separator.clone()]);
            true
        }
        [Ok(call), Err(Expr::Borrow(list)), ..] if named(list, name) => {
            let Some(value) = reduce(call, parts, items, ty) else { return false };
            *expr = value;
            true
        }
        _ => false,
    }
}

/// Sums only check the final total. A comparison may run early only on plain integers.
fn reduce(call: &str, parts: &[Result<String, Expr>], items: &Expr, ty: &str) -> Option<Expr> {
    let mut args = vec![items.clone()];
    let helper = match (call, ty, &parts[2..]) {
        ("crn::sum(", "Vec<i64>", [Ok(_), Err(line), Ok(_)]) => {
            args.push(line.clone());
            Helper::Sum
        }
        ("crn::sum_floats(", "Vec<f64>", [Ok(_)]) => Helper::SumFloats,

        ("crn::first(", "Vec<i64>", [Ok(_), Err(line), Ok(_), Err(order), Ok(end)])
            if end == ").clone()" =>
        {
            args.push(line.clone());
            args.push(integer_order(order)?);
            Helper::First
        }
        _ => return None,
    };
    Some(Expr::Help { helper, args })
}

/// The order on copied integers, in the direction of the original comparison.
fn integer_order(order: &Expr) -> Option<Expr> {
    let (left, right) = match order {
        Expr::Name(name) if name == "std::cmp::Ord::cmp" => ("a", "b"),
        Expr::Closure { params, value } => {
            let [a, b] = params.as_slice() else { return None };
            let Expr::Help { helper: Helper::OrderAny, args } = &**value else { return None };
            let [x, y, _] = args.as_slice() else { return None };

            if !named(x, b) || !named(y, a) {
                return None;
            }
            ("b", "a")
        }
        _ => return None,
    };
    let value = Expr::name(left).method("cmp", vec![Expr::name(right).borrow()]);
    Some(Expr::Closure { params: vec!["a".into(), "b".into()], value: Box::new(value) })
}
