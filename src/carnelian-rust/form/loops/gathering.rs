//! Loops that only fill a new list, as one value.

use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// Writes such loops in these lines with `map` and `collect`.
pub fn gathering(lines: &mut Vec<Stmt>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(gathering);
        line.kind.values_mut().into_iter().for_each(inside);
    }

    let mut at = 1;
    while at < lines.len() {
        if by_number(lines, at) || collects(lines, at) {
            at = 1;
        } else {
            at += 1;
        }
    }
}

/// The loops in the lines of a value.
fn inside(value: &mut Expr) {
    value.change_lines(gathering);
    value.all_parts_mut().into_iter().for_each(inside);
}

/// `let count = all.len(); for at in 0..count { let one = &all[at]; ... }` with a loop through the items.
fn by_number(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { mutable: false, name: count, value: Some(Expr::Written(len)), .. } =
        &lines[at - 1].kind
    else {
        return false;
    };
    let [Ok(before), Err(Expr::Name(all)), Ok(behind)] = len.as_slice() else { return false };
    let StmtKind::For { label, pattern, source, body } = &lines[at].kind else { return false };
    let Some((first, rest)) = body.split_first() else { return false };

    let StmtKind::Let { mutable: false, name: one, value: Some(found), .. } = &first.kind else {
        return false;
    };
    let is_item = matches!(found, Expr::Help { helper: Helper::Item, args }
        if matches!(args.as_slice(), [Expr::Borrow(of), Expr::Name(number), _]
            if number == pattern && matches!(&**of, Expr::Name(of) if of == all)));
    let is_whole = before == "(" && behind == ".len() as i64)" && is_each(source, count);

    // The list stays as it is, and nobody asks for the number.
    let is_free = |line: &Stmt| !line.says(all) && !line.says(pattern) && !line.says(count);
    let is_over = lines[at + 1..].iter().all(|line| !line.says(count));
    let is_known = !format!("{body:?}").contains("Rust");
    if !is_known || !is_item || !is_whole || !rest.iter().all(is_free) || !is_over {
        return false;
    }

    let kind = StmtKind::For {
        label: label.clone(),
        pattern: one.clone(),
        source: Expr::name(all).method("iter", vec![]),
        body: rest.to_vec(),
    };
    lines[at].kind = kind;
    lines.remove(at - 1);
    true
}

/// Whether something gives every number from 0 up to this one.
fn is_each(source: &Expr, count: &str) -> bool {
    let Expr::Written(parts) = source else { return false };
    let is_it = |part: &Expr, text: &str| matches!(part, Expr::Name(name) if name == text);
    match parts.as_slice() {
        [Ok(range), Err(from), Ok(_), Err(to), Ok(_), Err(step), Ok(_), Err(Expr::Line(_)), Ok(_)] => {
            range == "crn::range("
                && is_it(from, "0_i64")
                && is_it(to, count)
                && is_it(step, "1_i64")
        }
        _ => false,
    }
}

/// `let mut list = Vec::new(); for one in all { list.push(value) }` as `all.map(|one| value).collect()`.
fn collects(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { mutable: true, name: list, ty: Some(ty), value: Some(Expr::NoItems) } =
        &lines[at - 1].kind
    else {
        return false;
    };
    let StmtKind::For { pattern, source, body, .. } = &lines[at].kind else { return false };
    let Some((last, before)) = body.split_last() else { return false };
    let Some(value) = pushed(&last.kind, list) else { return false };

    let is_let = |line: &Stmt| matches!(line.kind, StmtKind::Let { .. });
    let is_free = !body[..before.len()].iter().any(|line| line.says(list)) && stays(body);
    let is_said = format!("{source:?}{value:?}").contains(&format!("Name({list:?})"));
    if !before.iter().all(is_let) || !is_free || is_said || !gives_items(source) {
        return false;
    }
    let Some(changes) = changes(&lines[at + 1..], list) else { return false };

    let value = match before {
        [] => value.clone(),
        before => Expr::Block { body: before.to_vec(), value: Box::new(value.clone()) },
    };
    let each = Expr::Closure { params: vec![pattern.clone()], value: Box::new(value) };
    let all = source.clone().method("map", vec![each]).method("collect", vec![]);

    let (name, ty, span) = (list.clone(), Some(ty.clone()), lines[at].span);
    let kind = StmtKind::Let { mutable: changes, name, ty, value: Some(all) };
    lines.splice(at - 1..=at, [Stmt { kind, span }]);
    true
}

/// What a line puts at the end of a list.
fn pushed<'a>(line: &'a StmtKind, list: &str) -> Option<&'a Expr> {
    let StmtKind::Value(Expr::Written(parts)) = line else { return None };
    match parts.as_slice() {
        [Err(Expr::Name(name)), Ok(push), Err(value), Ok(end)] => {
            (name == list && push == ".push(" && end == ")").then_some(value)
        }
        _ => None,
    }
}

/// Whether these lines leave for nowhere, and wait for nothing.
fn stays(lines: &[Stmt]) -> bool {
    let ways = ["Return(", "Break", "Continue", "Leave {", "OrLeave", "Try(", "Await(", "Rust"];
    let text = format!("{lines:?}");
    !ways.iter().any(|way| text.contains(way))
}

/// Whether a value gives one item after the other by itself.
fn gives_items(source: &Expr) -> bool {
    match source {
        Expr::Method { name, .. } => matches!(name.as_str(), "iter" | "map" | "chars" | "zip"),
        Expr::Written(parts) => {
            matches!(parts.first(), Some(Ok(text)) if text.starts_with("crn::range("))
        }
        _ => false,
    }
}

/// Whether lines change a list that they name, or `None` where that is not clear.
fn changes(lines: &[Stmt], list: &str) -> Option<bool> {
    let text = format!("{lines:?}");
    if text.contains("Rust(") || text.contains("RustInText(") {
        return None;
    }

    let name = format!("Name({list:?})");
    let mut is_changed = false;
    for (at, _) in text.match_indices(&name) {
        let (before, behind) = (&text[..at], &text[at + name.len()..]);
        let method = match behind.strip_prefix("), Ok(\".") {
            Some(text) if before.ends_with("Err(") => Some(text),
            _ if before.ends_with("on: ") => behind.strip_prefix(", name: \""),
            _ => None,
        };

        let is_lent = before.ends_with("BorrowMut(") || before.ends_with("&mut \"), Err(");
        is_changed |= is_lent || before.ends_with("place: ");
        if let Some(method) = method {
            let end = method.find(|one: char| !one.is_alphanumeric() && one != '_')?;
            match &method[..end] {
                "iter" | "len" | "to_vec" | "clone" | "is_empty" | "contains" | "join" => {}
                "push" | "sort" | "sort_by" => is_changed = true,
                _ => return None,
            }
        }
    }
    Some(is_changed)
}
