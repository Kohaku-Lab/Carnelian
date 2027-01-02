//! One borrow for several lines, or a field right in the line that needs it.

use std::collections::{HashMap, HashSet};

use crate::form::inline::{may_stop, put_in};
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::borrows::constants::same_constant;
use crate::form::tidy::borrows::still::{plain_names, still_until};
use crate::form::tidy::going::{each_block, each_value, times};
use crate::types::rust::bare;

/// Opens an object once in these lines, or reads it right in the line that needs it.
pub fn borrows(lines: &mut Vec<Stmt>, temporary: &HashSet<String>) {
    let plain = plain_names(lines);
    each_block(lines, &mut |lines| {
        same_constant(lines);
        let mut at = 0;
        while at < lines.len() {
            let end = still_until(lines, at, &plain);
            if end > at + 1 && !once_for_all(lines, at..end) {
                reads_there(lines, at..end, temporary);
            }
            at += 1;
        }
    });
}

/// The name of what a value opens.
pub fn opens(value: &Expr) -> Option<&String> {
    match value {
        Expr::Method { on, name, args } if name == "borrow" && args.is_empty() => match &**on {
            Expr::Name(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// How often lines open each name.
fn reads_of(lines: &mut [Stmt]) -> HashMap<String, usize> {
    let mut reads = HashMap::new();
    each_value(lines, &mut |one| {
        if let Some(name) = opens(one) {
            *reads.entry(name.clone()).or_default() += 1;
        }
    });
    reads
}

/// Opens an object once for lines that look into it several times.
fn once_for_all(lines: &mut Vec<Stmt>, run: std::ops::Range<usize>) -> bool {
    let reads = reads_of(&mut lines[run.clone()]);
    let mut names: Vec<(String, usize)> = reads.into_iter().filter(|one| one.1 > 1).collect();
    names.sort();
    for (name, count) in names {
        let part = &lines[run.clone()];
        let reads = part.iter().position(|line| times(std::slice::from_ref(line), &name) > 0);
        let first = run.start + reads.unwrap_or(0);
        if times(part, &name) != count || given_in(part, &name) {
            continue;
        }

        // One of the lines may give it a name already, and ends that later.
        let mut opening = (0..part.len()).filter(|at| {
            matches!(&part[*at].kind, StmtKind::Let { value: Some(value), .. } if opens(value) == Some(&name))
        });
        let (known, other) = (opening.next(), opening.next());

        // Otherwise the block has to end right here, so that nothing has to close it.
        if other.is_some() || (known.is_none() && run.end < lines.len()) {
            continue;
        }

        let one = match known {
            Some(at) => lines.remove(run.start + at),
            None => named(lines, &name, run.start),
        };
        let StmtKind::Let { name: guard, .. } = &one.kind else { continue };
        let guard = guard.clone();

        let end = run.end - usize::from(known.is_some());
        each_value(&mut lines[run.start..end], &mut |value| {
            if opens(value) == Some(&name) {
                *value = Expr::name(&guard);
            }
        });

        // It is opened where it is read first: what stops before that still does.
        lines.insert(first, one);
        return true;
    }
    false
}

/// Whether one of these lines gives this name to something.
fn given_in(lines: &[Stmt], name: &str) -> bool {
    lines.iter().any(|line| matches!(&line.kind, StmtKind::Let { name: one, .. } if one == name))
}

/// `let name_ = name.borrow();` with a name that no line says.
fn named(lines: &[Stmt], name: &str, at: usize) -> Stmt {
    let mut guard = format!("{}_", bare(name));
    while times(lines, &guard) > 0 {
        guard.push('_');
    }
    let value = Some(Expr::name(name).method("borrow", vec![]));
    let kind = StmtKind::Let { mutable: false, name: guard, ty: None, value };
    Stmt { kind, span: lines[at].span }
}

/// Reads fields right in the last line, which only shows them or works with them.
fn reads_there(lines: &mut Vec<Stmt>, run: std::ops::Range<usize>, temporary: &HashSet<String>) {
    if matches!(lines[run.end - 1].kind, StmtKind::Let { .. }) {
        return;
    }

    let mut end = run.end - 1;
    for at in run.rev().skip(1) {
        let StmtKind::Let { name, value: Some(value), .. } = &lines[at].kind else { return };
        let is_read = temporary.contains(name) && !may_stop(value) && is_field(value);
        if !is_read || times(&lines[at + 1..], name) != 1 || times(&lines[end..=end], name) != 1 {
            return;
        }

        let (name, value) = (name.clone(), value.clone());
        for one in lines[end].kind.values_mut() {
            put_in(one, &name, value.clone());
        }
        lines.remove(at);
        end -= 1;
    }
}

/// Whether a value is a field of something that is opened for that.
fn is_field(value: &Expr) -> bool {
    match value {
        Expr::Field { of, .. } => is_field(of) || opens(of).is_some(),
        Expr::Method { on, name, .. } if name == "borrow" => is_field(on),
        Expr::Cast { value, .. } => is_field(value),
        _ => false,
    }
}
