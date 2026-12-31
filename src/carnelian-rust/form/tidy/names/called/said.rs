//! Every word that lines say.

use std::collections::HashSet;

use crate::form::rust::{Expr, Stmt, StmtKind};

/// The words in these lines that are the name of a variable or a function, or could be.
pub fn said(lines: &mut [Stmt]) -> HashSet<String> {
    let mut found = HashSet::new();
    in_lines(lines, &mut found);
    found
}

/// The same, added to those that are found.
fn in_lines(lines: &mut [Stmt], found: &mut HashSet<String>) {
    for line in lines {
        match &mut line.kind {
            StmtKind::Rust(text) | StmtKind::RustInText(text) => words(text, found),

            StmtKind::Let { name, .. }
            | StmtKind::LetSome { name, .. }
            | StmtKind::Collect { name, .. }
            | StmtKind::For { pattern: name, .. } => words(name, found),

            StmtKind::LetList { parts, list, .. } => {
                parts.iter().for_each(|part| words(part, found));
                words(list, found);
            }

            StmtKind::Match { takes, arms, .. } => {
                takes.iter().for_each(|takes| words(takes, found));
                for arm in arms {
                    words(&arm.pattern, found);
                    arm.guard.iter_mut().for_each(|guard| in_value(guard, found));
                }
            }
            _ => {}
        }

        line.kind.values_mut().into_iter().for_each(|value| in_value(value, found));
        line.kind.blocks_mut().into_iter().for_each(|below| in_lines(below, found));
    }
}

/// The words of a value and of the lines in it.
fn in_value(value: &mut Expr, found: &mut HashSet<String>) {
    match value {
        Expr::Name(text)
        | Expr::Call { function: text, .. }
        | Expr::IsSome { name: text, .. }
        | Expr::IsLet { pattern: text, .. } => words(text, found),

        Expr::Format { template, .. } | Expr::Assert { template, .. } => {
            template.split('{').skip(1).for_each(|text| {
                let end = text.find(|one: char| !one.is_alphanumeric() && one != '_');
                found.insert(text[..end.unwrap_or(text.len())].to_owned());
            });
        }

        Expr::Written(parts) => parts.iter().flatten().for_each(|text| words(text, found)),
        Expr::Closure { params, .. } | Expr::Function { params, .. } => {
            params.iter().for_each(|text| words(text, found));
        }
        Expr::OrLeave { ways, .. } => ways.iter().for_each(|(text, _)| words(text, found)),
        _ => {}
    }

    if let Some(lines) = value.lines_mut() {
        in_lines(lines, found);
    }
    value.all_parts_mut().into_iter().for_each(|part| in_value(part, found));
}

/// The words of a text of Rust, but for those behind a dot or in a path, which are never a variable.
fn words(text: &str, found: &mut HashSet<String>) {
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let mut at = 0;
    while let Some(start) = text[at..].find(is_word).map(|start| at + start) {
        let end = text[start..].find(|one| !is_word(one)).map_or(text.len(), |end| start + end);
        let before = &text[..start];
        let is_member = before.ends_with('.') && !before.ends_with("..");

        // Behind a function may stand its types, as in `shown::<i64>`.
        let behind = &text[end..];
        let is_path =
            before.ends_with("::") || (behind.starts_with("::") && !behind.starts_with("::<"));
        if !is_member && !is_path {
            found.insert(text[start..end].to_owned());
        }
        at = end;
    }
}
