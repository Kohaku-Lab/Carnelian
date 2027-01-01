//! All lines and all values of a function, from the inside to the outside.

use std::collections::HashSet;

use crate::form::cases::with_word;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Lets something change every block, the ones below it first. The value at the end of one is its last line.
pub fn each_block(lines: &mut Vec<Stmt>, change: &mut dyn FnMut(&mut Vec<Stmt>)) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| each_block(below, change));
        line.kind.values_mut().into_iter().for_each(|value| blocks_in(value, change));
    }
    change(lines);
}

/// The same for the blocks in a value.
fn blocks_in(value: &mut Expr, change: &mut dyn FnMut(&mut Vec<Stmt>)) {
    value.all_parts_mut().into_iter().for_each(|part| blocks_in(part, change));
    value.change_lines(|lines| each_block(lines, change));
}

/// Lets something change every value, the parts of one first.
pub fn each_value(lines: &mut [Stmt], change: &mut dyn FnMut(&mut Expr)) {
    for line in lines {
        line.kind.values_mut().into_iter().for_each(|value| values_in(value, change));
        if let StmtKind::Match { arms, .. } = &mut line.kind {
            let guards = arms.iter_mut().filter_map(|arm| arm.guard.as_mut());
            guards.for_each(|guard| values_in(guard, change));
        }
        line.kind.blocks_mut().into_iter().for_each(|below| each_value(below, change));
    }
}

/// The same for one value and what is in it.
pub fn values_in(value: &mut Expr, change: &mut dyn FnMut(&mut Expr)) {
    if let Some(lines) = value.lines_mut() {
        each_value(lines, change);
    }
    value.all_parts_mut().into_iter().for_each(|part| values_in(part, change));
    change(value);
}

/// The names that lines give to something, in all blocks below them.
pub fn given(lines: &mut Vec<Stmt>) -> HashSet<String> {
    let mut found = HashSet::new();
    each_block(lines, &mut |lines| {
        for line in lines {
            match &line.kind {
                StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } => {
                    found.insert(name.clone());
                }

                StmtKind::For { pattern, .. } => found.extend(words(pattern)),

                StmtKind::Match { arms, takes, .. } => {
                    found.extend(arms.iter().flat_map(|arm| words(&arm.pattern)));
                    found.extend(takes.iter().flat_map(|takes| words(takes)));
                }

                StmtKind::If { condition: Expr::IsSome { name, .. }, .. }
                | StmtKind::While { condition: Some(Expr::IsSome { name, .. }), .. } => {
                    found.insert(name.clone());
                }

                StmtKind::If { condition: Expr::IsLet { pattern, .. }, .. } => {
                    found.extend(words(pattern));
                }
                StmtKind::LetList { parts, .. } => found.extend(parts.iter().cloned()),
                _ => {}
            }
        }
    });
    found
}

/// The words of a pattern.
fn words(text: &str) -> Vec<String> {
    let all = text.split(|one: char| !one.is_alphanumeric() && one != '_');
    all.filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

/// Binding sites include the local handles that a closure captures in a block expression.
fn bindings(lines: &mut [Stmt], from: &str, to: &str) {
    for line in lines.iter_mut() {
        match &mut line.kind {
            StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } if name == from => {
                *name = to.to_owned();
            }
            StmtKind::Collect { name, .. } if name == from => *name = to.to_owned(),

            StmtKind::For { pattern, .. } => *pattern = with_word(pattern, from, to),
            StmtKind::LetList { parts, list, .. } => {
                parts.iter_mut().chain([list]).for_each(|text| *text = with_word(text, from, to));
            }

            StmtKind::Match { takes, arms, .. } => {
                let patterns = arms.iter_mut().map(|arm| &mut arm.pattern);
                takes.iter_mut().chain(patterns).for_each(|text| *text = with_word(text, from, to));
            }
            _ => {}
        }

        line.kind.blocks_mut().into_iter().for_each(|below| bindings(below, from, to));
    }
}

/// Lets lines say `to` wherever they say `from`.
pub fn rename(lines: &mut [Stmt], from: &str, to: &str) {
    bindings(lines, from, to);
    each_value(lines, &mut |value| {
        if let Some(inner) = value.lines_mut() {
            bindings(inner, from, to);
        }
        match value {
            Expr::Name(name) | Expr::IsSome { name, .. } | Expr::IsLet { pattern: name, .. } => {
                *name = with_word(name, from, to)
            }

            Expr::Closure { params, .. } | Expr::Function { params, .. } => {
                params.iter_mut().for_each(|text| *text = with_word(text, from, to));
            }
            Expr::OrLeave { ways, .. } => {
                ways.iter_mut().for_each(|(text, _)| *text = with_word(text, from, to));
            }

            Expr::Format { template, .. } | Expr::Assert { template, .. } => {
                *template = template.replace(&format!("{{{from}}}"), &format!("{{{to}}}"));
                *template = template.replace(&format!("{{{from}:"), &format!("{{{to}:"));
            }
            Expr::Written(parts) => {
                for text in parts.iter_mut().flatten() {
                    *text = with_word(text, from, to);
                }
            }
            _ => {}
        }
    });
}

/// How often lines say a name, also in Rust that is written out.
pub fn times(lines: &[Stmt], name: &str) -> usize {
    // What a debug text puts around a word is no part of one.
    let text = format!("{lines:?}");
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let all = text.match_indices(name);

    all.filter(|(at, _)| {
        let before = &text[..*at];
        // A field or a method may have the name of a variable.
        let is_let = before.ends_with("mutable: false, name: \"")
            || before.ends_with("mutable: true, name: \"");
        let is_member = before.ends_with(", name: \"") && !is_let;
        !is_member && !before.ends_with(is_word) && !text[at + name.len()..].starts_with(is_word)
    })
    .count()
}
