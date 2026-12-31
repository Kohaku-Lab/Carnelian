//! Short-circuit tests and reductions over a single walk.

use std::collections::HashSet;

use crate::form::inline::said_in;
use crate::form::loops::gathering::{mentions, method, named, opposite, stays};
use crate::form::loops::heads::gives_items;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// An immediately extended local vector can borrow an independent slice directly.
pub(super) fn extending(lines: &mut Vec<Stmt>, at: usize, copyable: &HashSet<String>) -> bool {
    let StmtKind::Let { mutable: false, name, value: Some(from), .. } = &lines[at - 1].kind else {
        return false;
    };
    let Some(slice) = copied(from) else { return false };
    if !copyable.contains(name) || lines[at + 1..].iter().any(|line| line.says(name)) {
        return false;
    }

    let arg = match slice {
        Expr::Help { helper: Helper::Slice, .. } => slice.clone(),
        Expr::Method { name, .. } if name == "borrow" => slice.clone().deref().borrow(),
        _ => return false,
    };
    match &lines[at].kind {
        StmtKind::Value(Expr::Written(parts)) => {
            let [Err(Expr::Name(dest)), Ok(call), Err(Expr::Borrow(input)), Ok(end)] =
                parts.as_slice()
            else {
                return false;
            };
            let value = copied(input).unwrap_or(input);
            if call != ".extend_from_slice("
                || end != ")"
                || !named(value, name)
                || mentions(from, dest)
            {
                return false;
            }
            lines[at].kind =
                StmtKind::Value(Expr::name(dest).method("extend_from_slice", vec![arg]));
        }

        StmtKind::Let { value: Some(Expr::Block { body, .. }), .. } => {
            let [init, add] = body.as_slice() else { return false };
            let StmtKind::Let { name: target, value: Some(Expr::Name(left)), .. } = &init.kind
            else {
                return false;
            };
            let StmtKind::Value(Expr::Method { on, name: call, args }) = &add.kind else {
                return false;
            };
            let [Expr::Borrow(input)] = args.as_slice() else { return false };
            if call != "extend_from_slice"
                || !named(on, target)
                || !named(input, name)
                || mentions(from, left)
                || mentions(from, target)
                || left == name
            {
                return false;
            }
            replace_argument(&mut lines[at], arg);
        }
        _ => return false,
    }
    lines.remove(at - 1);
    true
}

/// A copy of a slice made by an expression or by a call template.
fn copied(expr: &Expr) -> Option<&Expr> {
    if let Expr::Written(parts) = expr {
        if let [Err(source), Ok(to)] = parts.as_slice() {
            return (to == ".to_vec()").then_some(source);
        }
    }
    method(expr, "to_vec")
}

/// Sets the slice appended to the reused left vector.
fn replace_argument(line: &mut Stmt, arg: Expr) {
    if let StmtKind::Let { value: Some(Expr::Block { body, .. }), .. } = &mut line.kind {
        if let StmtKind::Value(Expr::Method { args, .. }) = &mut body[1].kind {
            args[0] = arg;
        }
    }
}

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
            if ty != "Vec<String>" || !matches!(separator, Expr::Name(_) | Expr::Text(_)) {
                return false;
            }
            if matches!(separator, Expr::Name(s) if mentions(items, s)) {
                return false;
            }
            *expr = joined(items, slice, separator);
            true
        }
        [Ok(start), Err(list), Ok(end)]
            if start == "(" && end == ".len() as i64)" && named(list, name) =>
        {
            let Some(count) = counted(items, ty) else { return false };
            *expr = count;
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

/// The iterator before a final copy of each item.
fn before_copy<'a>(items: &'a Expr, copy: &str) -> Option<&'a Expr> {
    let Expr::Method { on, name, args } = items else { return None };
    let [Expr::Closure { params, value }] = args.as_slice() else { return None };
    let [part] = params.as_slice() else { return None };
    (name == "map" && named(method(value, copy)?, part)).then_some(on)
}

/// The text of a slice or a single traversal, including empty pieces.
fn joined(items: &Expr, slice: Option<&Expr>, separator: &Expr) -> Expr {
    if let Some(slice) = slice {
        return slice.clone().method("join", vec![separator.clone()]);
    }
    let items = before_copy(items, "to_owned").unwrap_or(items).clone();
    if matches!(separator, Expr::Text(text) if text.is_empty()) {
        return items.method("collect::<String>", vec![]);
    }
    Expr::Help { helper: Helper::JoinText, args: vec![items, separator.clone()] }
}

/// A count of a walk that does not retain objects whose lifetime could be observed.
fn counted(items: &Expr, ty: &str) -> Option<Expr> {
    let mut walk = items.clone();
    if !matches!(ty, "Vec<i64>" | "Vec<f64>" | "Vec<bool>" | "Vec<String>") {
        return None;
    }

    if let Expr::Method { name, args, .. } = &mut walk {
        if let ("map", [Expr::Closure { value, .. }]) = (name.as_str(), args.as_mut_slice()) {
            if let Some(item @ Expr::Help { helper: Helper::Item, args }) =
                method(value, "to_owned")
            {
                if matches!(args.first(), Some(Expr::Name(_))) {
                    **value = item.clone();
                }
            }
        }
    }
    Some(walk.method("count", vec![]).cast("i64"))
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
