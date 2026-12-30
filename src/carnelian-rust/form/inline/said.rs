//! How often each name is said.

use std::collections::{HashMap, HashSet};

use crate::form::rust::{Expr, Stmt, StmtKind};

/// Those of the temporary names that lines use once.
pub fn said_once(lines: &mut [Stmt], temporary: &HashSet<String>) -> HashSet<String> {
    let mut said = HashMap::new();
    count(lines, &mut said);
    let once = |name: &&String| said.get(*name) == Some(&1);
    temporary.iter().filter(once).cloned().collect()
}

/// How often lines say each word that could be a name.
fn count(lines: &mut [Stmt], said: &mut HashMap<String, usize>) {
    for line in lines {
        match &line.kind {
            StmtKind::Rust(text) | StmtKind::RustInText(text) => words(text, said),

            StmtKind::Match { takes, arms, .. } => {
                takes.iter().for_each(|text| words(text, said));
                // A pattern gives names, and uses none.
                for arm in arms {
                    arm.guard.iter().for_each(|guard| count_value(guard, said));
                }
            }
            StmtKind::LetList { list, .. } => words(list, said),
            _ => {}
        }

        line.kind.values_mut().into_iter().for_each(|value| count_all(value, said));
        line.kind.blocks_mut().into_iter().for_each(|below| count(below, said));
    }
}

/// The words of a value and of the lines in it.
fn count_all(value: &mut Expr, said: &mut HashMap<String, usize>) {
    match value {
        Expr::Name(text) => words(text, said),
        Expr::Format { template, .. } | Expr::Assert { template, .. } => words(template, said),
        Expr::Written(parts) => {
            parts.iter().filter_map(|part| part.as_ref().ok()).for_each(|text| words(text, said));
        }
        _ => {}
    }

    if let Some(lines) = value.lines_mut() {
        count(lines, said);
    }
    value.all_parts_mut().into_iter().for_each(|part| count_all(part, said));
}

/// How often each name is said in a value without lines.
pub fn said_in(value: &Expr) -> HashMap<String, usize> {
    let mut said = HashMap::new();
    count_value(value, &mut said);
    said
}

/// The names of a value without lines.
pub fn count_value(value: &Expr, said: &mut HashMap<String, usize>) {
    if let Expr::Name(text) = value {
        words(text, said);
    }
    value.parts().into_iter().flatten().for_each(|part| count_value(part, said));
}

/// The words of a text of Rust.
fn words(text: &str, said: &mut HashMap<String, usize>) {
    let all = text.split(|one: char| !one.is_alphanumeric() && one != '_');
    for word in all.filter(|word| !word.is_empty()) {
        *said.entry(word.to_owned()).or_default() += 1;
    }
}
