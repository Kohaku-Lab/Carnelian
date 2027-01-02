//! How often each name is said.

use std::collections::{HashMap, HashSet};

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::types::rust::words;

/// Those of the temporary names that lines use once. Lines that stand in several places, as those of `finally`
/// do, name a thing in each.
pub fn said_once(lines: &mut [Stmt], temporary: &HashSet<String>) -> HashSet<String> {
    let mut said = HashMap::new();
    count(lines, &mut said);
    let mut made = HashMap::new();
    named(lines, &mut made);

    let once = |name: &&String| {
        said.get(*name).is_some_and(|times| times == made.get(*name).unwrap_or(&1))
    };
    temporary.iter().filter(once).cloned().collect()
}

/// How often lines give each name to something.
fn named(lines: &mut [Stmt], made: &mut HashMap<String, usize>) {
    for line in lines {
        if let StmtKind::Let { name, .. } = &line.kind {
            *made.entry(name.clone()).or_default() += 1;
        }
        line.kind.values_mut().into_iter().for_each(|value| named_in(value, made));
        line.kind.blocks_mut().into_iter().for_each(|below| named(below, made));
    }
}

/// The same for the lines in a value.
fn named_in(value: &mut Expr, made: &mut HashMap<String, usize>) {
    if let Some(lines) = value.lines_mut() {
        named(lines, made);
    }
    value.all_parts_mut().into_iter().for_each(|part| named_in(part, made));
}

/// How often lines say each word that could be a name.
fn count(lines: &mut [Stmt], said: &mut HashMap<String, usize>) {
    for line in lines {
        match &line.kind {
            StmtKind::Rust(text) | StmtKind::RustInText(text) => count_words(text, said),

            StmtKind::Match { takes, arms, .. } => {
                // One that begins here is no use of it.
                let uses = takes.iter().filter(|text| !text.starts_with("let "));
                uses.for_each(|text| count_words(text, said));
                // A pattern gives names, and uses none.
                for arm in arms {
                    arm.guard.iter().for_each(|guard| count_value(guard, said));
                }
            }
            StmtKind::LetList { list, .. } => count_words(list, said),
            _ => {}
        }

        line.kind.values_mut().into_iter().for_each(|value| count_all(value, said));
        line.kind.blocks_mut().into_iter().for_each(|below| count(below, said));
    }
}

/// The words of a value and of the lines in it.
fn count_all(value: &mut Expr, said: &mut HashMap<String, usize>) {
    match value {
        Expr::Name(text) => count_words(text, said),
        Expr::Format { template, .. } | Expr::Assert { template, .. } => {
            count_words(template, said)
        }

        Expr::Written(parts) => {
            parts
                .iter()
                .filter_map(|part| part.as_ref().ok())
                .for_each(|text| count_words(text, said));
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
        count_words(text, said);
    }
    value.parts().into_iter().flatten().for_each(|part| count_value(part, said));
}

/// The words of a text of Rust.
fn count_words(text: &str, said: &mut HashMap<String, usize>) {
    for word in words(text) {
        *said.entry(word.to_owned()).or_default() += 1;
    }
}
