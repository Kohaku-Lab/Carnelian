//! What a function closes right before it ends, where it goes away by itself in the same order.

use std::collections::HashMap;

use crate::form::inline::count_value;
use crate::form::questions::Known;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Leaves out what closes something right before a `return` that would do it, too.
pub fn closing(lines: &mut Vec<Stmt>, known: &Known) {
    block(lines, known, &mut Vec::new());
}

/// The lines of a block. `begun` are the names that began before them, in their order.
fn block(lines: &mut Vec<Stmt>, known: &Known, begun: &mut Vec<String>) {
    let outside = begun.len();
    let mut at = 0;
    while at < lines.len() {
        let count = lines[at..].iter().take_while(|line| closed(line).is_some()).count();
        if count > 0 && ends(&lines[at..at + count], lines.get(at + count), known, begun) {
            lines.drain(at..at + count);
        }

        let next = lines.get(at + 1).and_then(|line| match &line.kind {
            StmtKind::Match { subject: Expr::Name(name), .. } => Some(name.clone()),
            _ => None,
        });
        let line = &mut lines[at].kind;
        line.values_mut().into_iter().for_each(|value| inside(value, known, begun));
        let inner = begun.len();
        if let StmtKind::For { pattern, .. } = &*line {
            begun.extend(words(pattern));
        }
        line.blocks_mut().into_iter().for_each(|below| block(below, known, begun));
        begun.truncate(inner);

        // What the next line takes apart is gone behind it.
        let is_taken = |name: &str| matches!(next.as_ref(), Some(one) if one == name);
        match &*line {
            StmtKind::Let { name, .. } if is_taken(name) => {}
            StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } => {
                begun.push(name.clone());
            }
            StmtKind::LetList { parts, .. } => begun.extend(parts.iter().cloned()),
            StmtKind::Match { takes: Some(takes), .. } if takes.starts_with("let ") => {
                begun.extend(words(takes));
            }
            _ => {}
        }
        at += 1;
    }
    begun.truncate(outside);
}

/// The lines in a value. A closure ends for itself.
fn inside(value: &mut Expr, known: &Known, begun: &mut Vec<String>) {
    let is_closure = matches!(value, Expr::Function { .. });
    if let Some(lines) = value.lines_mut() {
        match is_closure {
            true => block(lines, known, &mut Vec::new()),
            false => block(lines, known, begun),
        }
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, known, begun));
}

/// The name that a line only closes.
fn closed(line: &Stmt) -> Option<&str> {
    let StmtKind::Value(Expr::Call { function, args }) = &line.kind else { return None };
    match args.as_slice() {
        [Expr::Name(name)] if function == "std::mem::drop" => Some(name),
        _ => None,
    }
}

/// Whether the end of the function closes the same things in the same order, and nothing else that
/// somebody could notice comes between them.
fn ends(closes: &[Stmt], next: Option<&Stmt>, known: &Known, begun: &[String]) -> bool {
    let Some(Stmt { kind: StmtKind::Return(value), .. }) = next else { return false };
    let names: Vec<&str> = closes.iter().filter_map(closed).collect();
    let places: Option<Vec<usize>> =
        names.iter().map(|name| begun.iter().rposition(|one| one == name)).collect();
    let Some(first) = places.and_then(|places| places.into_iter().min()) else { return false };

    // What the caller gets does not go away here.
    let mut used = HashMap::new();
    value.iter().for_each(|value| count_value(value, &mut used));
    let later = begun[first..].iter().rev().filter(|one| !used.contains_key(*one));
    let later = later.map(String::as_str);
    let heard = later.filter(|one| names.contains(one) || !known.quiet.contains(*one));

    // The value is worked out while they are still open now.
    let is_new = |name: &String| begun[first..].contains(name);
    let is_there = value.as_ref().is_none_or(|value| is_only_put_in(value, &is_new));
    heard.eq(names.iter().copied()) && is_there
}

/// Whether a value is a name, with nothing but `Ok`, `Err` and a case of an error around it.
fn is_only_put_in(value: &Expr, is_new: &impl Fn(&String) -> bool) -> bool {
    match value {
        Expr::Name(name) => is_new(name),
        Expr::Unit => true,
        Expr::Call { function, args } => {
            let last = function.rsplit("::").next().unwrap_or(function);
            last.starts_with(char::is_uppercase)
                && args.iter().all(|one| is_only_put_in(one, is_new))
        }
        _ => false,
    }
}

/// The names in a pattern, and other words that hurt nobody.
fn words(text: &str) -> Vec<String> {
    let all = text.split(|one: char| !one.is_alphanumeric() && one != '_');
    all.filter(|one| !matches!(*one, "" | "let" | "mut")).map(str::to_owned).collect()
}
