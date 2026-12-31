//! One name for things that are not there at the same time.

use std::collections::HashSet;

use crate::form::cases::{said_once_in, with_word};
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{rename, times};
use crate::types::rust::{choose, RustKind};

/// Lets lines call things what the program calls them, where nobody asks for another thing of that name any
/// more. `item_` is `item` then, from its line to the end of its block.
pub fn same_names(lines: &mut [Stmt]) {
    let mut at = 0;
    while at < lines.len() {
        in_line(&mut lines[at]);
        let name = match &lines[at].kind {
            StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } => Some(name.clone()),
            _ => None,
        };

        if let Some((name, short)) = name.and_then(|name| shorter(&name, &[&lines[at + 1..]])) {
            rename(&mut lines[at + 1..], &name, &short);
            if let StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } = &mut lines[at].kind
            {
                *name = short;
            }
        }
        at += 1;
    }
}

/// The names that a line gives to what stands below it.
fn in_line(line: &mut Stmt) {
    match &mut line.kind {
        StmtKind::For { pattern, body, .. } => in_pattern(pattern, body),
        StmtKind::If { condition: Expr::IsLet { pattern, .. }, body, .. } => {
            in_pattern(pattern, body);
        }
        StmtKind::If { condition: Expr::IsSome { name, .. }, body, .. }
        | StmtKind::While { condition: Some(Expr::IsSome { name, .. }), body, .. } => {
            in_pattern(name, body);
        }

        StmtKind::Match { arms, .. } => {
            for arm in arms.iter_mut().filter(|arm| arm.guard.is_none()) {
                in_pattern(&mut arm.pattern, &mut arm.body);
            }
        }
        _ => {}
    }

    line.kind.values_mut().into_iter().for_each(in_value);
    line.kind.blocks_mut().into_iter().for_each(|below| same_names(below));
}

/// The names in the lines of a value, and those of the parameters of a function.
fn in_value(value: &mut Expr) {
    if let Expr::Closure { params, value } = value {
        for param in params {
            let mut line =
                vec![Stmt { kind: StmtKind::Last((**value).clone()), span: Default::default() }];
            in_pattern(param, &mut line);
            if let Some(Stmt { kind: StmtKind::Last(made), .. }) = line.pop() {
                **value = made;
            }
        }
    }

    value.change_lines(|lines| same_names(lines));
    value.all_parts_mut().into_iter().for_each(in_value);
}

/// The names in a pattern, for the lines that it is for.
fn in_pattern(pattern: &mut String, body: &mut [Stmt]) {
    let words = pattern.split(|one: char| !one.is_alphanumeric() && one != '_');
    let words: HashSet<String> =
        words.filter(|word| word.ends_with('_')).map(str::to_owned).collect();
    for word in words {
        let Some((name, short)) = shorter(&word, &[body]) else { continue };
        if with_word(pattern, &short, "") != *pattern {
            continue;
        }
        rename(body, &name, &short);
        *pattern = said_once_in(&with_word(pattern, &name, &short), &short);
    }
}

/// A name with fewer lines behind it that none of these lines say. One with a capital letter may be a constant.
fn shorter(name: &str, lines: &[&[Stmt]]) -> Option<(String, String)> {
    let base = name.trim_end_matches('_');
    if base == "self" || !base.starts_with(|one: char| one.is_lowercase()) {
        return None;
    }

    // A word of Rust keeps what makes it a name.
    let is_free = |short: &String| {
        choose(short, RustKind::Local, &HashSet::new()) == *short
            && lines.iter().all(|lines| times(lines, short) == 0)
    };
    let all = (base.len()..name.len()).map(|end| name[..end].to_owned());
    all.into_iter().find(is_free).map(|short| (name.to_owned(), short))
}
