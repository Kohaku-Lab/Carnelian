//! Loops that only fill a new list, as one value.

use std::collections::HashSet;

use crate::form::loops::consuming::{consume, extending, testing};
use crate::form::loops::heads::by_number;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::source::Span;

/// Writes such loops in these lines with `map` and `collect`.
pub fn gathering(lines: &mut Vec<Stmt>, copyable: &HashSet<String>) {
    crate::form::tidy::each_block(lines, &mut |lines| {
        let mut at = 1;
        while at < lines.len() {
            let smaller = by_number(lines, at)
                || testing(lines, at)
                || collects(lines, at)
                || extending(lines, at, copyable);
            at = if smaller { 1 } else { at + 1 };
        }
    });
}

/// `let mut list = Vec::new(); for one in all { list.push(value) }` as `all.map(|one| value).collect()`.
fn collects(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { mutable: true, name: list, ty: Some(ty), value: Some(Expr::NoItems) } =
        &lines[at - 1].kind
    else {
        return false;
    };
    let StmtKind::For { label, pattern, source, body, is_slice } = &lines[at].kind else {
        return false;
    };
    let Some((last, before)) = body.split_last() else { return false };
    let Some(value) = pushed(&last.kind, list) else { return false };

    if before.iter().any(|line| line.says(list)) || mentions(source, list) || mentions(value, list)
    {
        return false;
    }

    let (source, before) = filtered(source, pattern, label.as_deref(), before, value);
    let source = if gives_items(&source) { source } else { source.method("into_iter", vec![]) };
    let Some((items, asks)) = mapped(source, pattern, before, (value, last.span)) else {
        return false;
    };
    let Some(mutable) = changes(&lines[at + 1..], list) else { return false };
    let slice = if *is_slice { copied_slice(&items, ty) } else { None };
    let (list, ty) = (list.clone(), ty.clone());
    if !mutable && !asks && consume(&mut lines[at + 1..], &list, &ty, &items, slice.as_ref()) {
        lines.drain(at - 1..=at);
        return true;
    }

    let all = if asks {
        Expr::Try(Box::new(items.method("collect::<Result<_, _>>", vec![])))
    } else if let Some(slice) = slice {
        slice.method("to_vec", vec![])
    } else {
        items.method("collect", vec![])
    };
    let (name, ty, span) = (list, Some(ty), lines[at].span);
    let kind = StmtKind::Let { mutable, name, ty, value: Some(all) };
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

/// The condition for keeping an item, if a loop skips some items at the start.
fn filtered<'a>(
    source: &Expr,
    pattern: &str,
    label: Option<&str>,
    before: &'a [Stmt],
    pushed: &Expr,
) -> (Expr, &'a [Stmt]) {
    let unchanged = (source.clone(), before);
    let pos = before.iter().take_while(|x| matches!(x.kind, StmtKind::Let { .. })).count();
    let (locals, test) = before.split_at(pos);
    let Some((first, rest)) = test.split_first() else { return unchanged };
    let StmtKind::If { condition, body, otherwise } = &first.kind else { return unchanged };

    let [skip] = body.as_slice() else { return unchanged };
    let skips = match &skip.kind {
        StmtKind::Continue => true,
        StmtKind::ContinueAt(to) => label == Some(to),
        _ => false,
    };

    if !otherwise.is_empty() || !skips || !stays(condition) || !can_filter(source) {
        return unchanged;
    }

    let mut keep = opposite(condition);
    if !locals.is_empty() {
        for line in locals {
            let StmtKind::Let { name, value: Some(expr), ty: Some(ty), .. } = &line.kind else {
                return unchanged;
            };

            if !matches!(ty.as_str(), "bool" | "i64" | "f64")
                || !stays(expr)
                || mentions(pushed, name)
                || rest.iter().any(|s| s.says(name))
            {
                return unchanged;
            }
        }
        let (body, at) = (locals.to_vec(), Some(first.span));
        keep = Expr::Block { body, value: Box::new(keep), at };
    }

    if matches!(keep, Expr::Bool(true)) {
        return (source.clone(), rest);
    }
    let param = if mentions(&keep, pattern) { format!("&{pattern}") } else { "_".into() };
    let params = vec![param];
    let check = Expr::Closure { params, value: Box::new(keep) };
    (source.clone().method("filter", vec![check]), rest)
}

/// Whether the predicate can take a copy of what it sees behind a reference.
fn can_filter(source: &Expr) -> bool {
    match source {
        Expr::Method { name, args, .. } if name == "map" => {
            matches!(args.as_slice(), [Expr::Name(get)] if get == "String::as_str" || get == "Vec::as_slice")
        }
        Expr::Method { name, .. } => matches!(name.as_str(), "iter" | "keys" | "copied" | "chars"),
        Expr::Written(_) | Expr::Range { .. } => gives_items(source),
        _ => false,
    }
}

/// A map and whether its final operation can return an error to the caller.
fn mapped(
    source: Expr,
    pattern: &str,
    before: &[Stmt],
    (value, at): (&Expr, Span),
) -> Option<(Expr, bool)> {
    let local =
        |line: &Stmt| matches!(&line.kind, StmtKind::Let { value: Some(expr), .. } if stays(expr));
    let asks = matches!(value, Expr::Try(_));
    let item = if let Expr::Try(inner) = value { inner } else { value };
    if !before.iter().all(local) || !stays(item) {
        return None;
    }

    if before.is_empty() && !asks {
        if matches!(item, Expr::Name(x) if x == pattern) {
            return Some((source, false));
        }

        if let Expr::Method { on, name, args } = item {
            if name == "clone"
                && args.is_empty()
                && named(on, pattern)
                && method(&source, "iter").is_some()
            {
                return Some((source.method("cloned", vec![]), false));
            }
        }
    }

    let value = match before {
        [] => item.clone(),
        _ => {
            let (body, at) = (before.to_vec(), Some(at));
            Expr::Block { body, value: Box::new(item.clone()), at }
        }
    };
    let used = mentions(&value, pattern) || pattern.contains(',');
    let param = if used { pattern } else { "_" };
    let each = Expr::Closure { params: vec![param.to_owned()], value: Box::new(value) };
    Some((source.method("map", vec![each]), asks))
}

/// The underlying slice when the loop just takes a copy of every item.
pub(super) fn copied_slice(items: &Expr, ty: &str) -> Option<Expr> {
    let mut source = method(items, "copied").or_else(|| method(items, "cloned"));
    if ty == "Vec<String>" {
        if let Expr::Method { name, on, args } = items {
            if let [Expr::Closure { params, value }] = args.as_slice() {
                let [x] = params.as_slice() else { return None };
                if name == "map" && named(method(value, "to_owned")?, x) {
                    source = string_items(on);
                }
            }
        }
    }
    let base = method(source?, "iter")?;
    Some(match base {
        Expr::Borrow(x) => *x.clone(),
        one => one.clone(),
    })
}

/// The iterator before the conversion of each `String` to `&str`.
fn string_items(items: &Expr) -> Option<&Expr> {
    let Expr::Method { name, on, args } = items else { return None };
    let [part] = args.as_slice() else { return None };
    (name == "map" && named(part, "String::as_str")).then_some(on)
}

/// What a method without arguments is called on.
pub(super) fn method<'a>(expr: &'a Expr, wanted: &str) -> Option<&'a Expr> {
    match expr {
        Expr::Method { name, on, args } if name == wanted && args.is_empty() => Some(on),
        _ => None,
    }
}

/// Whether a value is just this name.
pub(super) fn named(expr: &Expr, wanted: &str) -> bool {
    matches!(expr, Expr::Name(x) if x == wanted)
}

/// Negates a test once.
pub(super) fn opposite(value: &Expr) -> Expr {
    match value {
        Expr::Not(inner) => *inner.clone(),
        other => Expr::Not(Box::new(other.clone())),
    }
}

/// Whether this value or any conditional part of it reads this name.
pub(super) fn mentions(value: &Expr, name: &str) -> bool {
    let text = format!("{value:?}");
    text.contains(&format!("Name({name:?})"))
        || text.contains(&format!("{{{name}}}"))
        || text.contains(&format!("{{{name}:"))
}

/// Whether the value leaves for nowhere and waits for nothing.
pub(super) fn stays(value: &Expr) -> bool {
    let ways = ["Return(", "Break", "Continue", "Leave {", "OrLeave", "Try(", "Await(", "Rust"];
    let text = format!("{value:?}");
    !ways.iter().any(|way| text.contains(way))
}

/// Whether a value gives one item after the other by itself.
pub(super) fn gives_items(source: &Expr) -> bool {
    match source {
        Expr::Method { name, .. } => {
            matches!(
                name.as_str(),
                "iter" | "keys" | "copied" | "cloned" | "map" | "chars" | "zip" | "filter"
            )
        }
        Expr::Range { to, .. } => to.is_some(),
        Expr::Written(parts) => {
            matches!(parts.first(), Some(Ok(text)) if text.starts_with("crn::range("))
                || matches!(parts.as_slice(), [Err(_), Ok(dots), Err(_)] if dots == "..")
                || matches!(parts.as_slice(), [Ok(a), Err(_), Ok(dots), Err(_), Ok(b)]
                    if a == "(" && dots == ".." && b == ")")
        }
        _ => false,
    }
}

/// Whether lines change a list that they name, or `None` where that is not clear.
pub(super) fn changes(lines: &[Stmt], list: &str) -> Option<bool> {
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
