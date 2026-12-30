//! The names of the program in the heads of loops.

use std::collections::HashSet;

use crate::form::cases::with_word;
use crate::form::inline::said::said_once;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Lets the loops in these lines name what they get.
pub fn naming(lines: &mut [Stmt], temporary: &HashSet<String>) {
    let once = said_once(lines, temporary);
    block(lines, &once);
}

/// The loops in one block and below it.
fn block(lines: &mut [Stmt], once: &HashSet<String>) {
    for line in lines {
        takes_name(&mut line.kind, once);

        match &mut line.kind {
            StmtKind::If { condition: Expr::IsLet { pattern, .. }, body, .. } => {
                takes_parts(pattern, body, once);
            }
            StmtKind::Match { arms, .. } => {
                arms.iter_mut().for_each(|arm| takes_parts(&mut arm.pattern, &mut arm.body, once));
            }
            _ => {}
        }

        line.kind.values_mut().into_iter().for_each(|value| inside(value, once));
        line.kind.blocks_mut().into_iter().for_each(|below| block(below, once));
    }
}

/// The loops in the lines of a value.
fn inside(value: &mut Expr, once: &HashSet<String>) {
    if let Some(lines) = value.lines_mut() {
        block(lines, once);
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, once));
}

/// Lets a pattern call its parts what the program calls them, where that is all that the first lines do.
fn takes_parts(pattern: &mut String, body: &mut Vec<Stmt>, once: &HashSet<String>) {
    let mut at = 0;
    while let Some(StmtKind::Let { mutable, name, value: Some(value), .. }) =
        body.get(at).map(|line| &line.kind)
    {
        let part = match value {
            Expr::Name(from) if !mutable && once.contains(from) => from,
            _ => {
                at += 1;
                continue;
            }
        };

        let changed = with_word(pattern, part, name);
        if changed == *pattern {
            at += 1;
            continue;
        }

        // A field that has the name already needs it only once.
        *pattern = changed.replace(&format!(" {name}: {name},"), &format!(" {name},"));
        *pattern = pattern.replace(&format!(" {name}: {name} }}"), &format!(" {name} }}"));
        body.remove(at);
    }
}

/// Lets a loop call its items what the program calls them, where that is all that its first lines do.
fn takes_name(line: &mut StmtKind, once: &HashSet<String>) {
    let (item, body) = match line {
        StmtKind::For { pattern, body, .. } => (pattern, body),
        StmtKind::While { condition: Some(Expr::IsSome { name, .. }), body, .. } => (name, body),
        _ => return,
    };

    while let Some(StmtKind::Let { mutable, name, value: Some(Expr::Name(from)), .. }) =
        body.first().map(|line| &line.kind)
    {
        let mut names: Vec<&str> = item.trim_matches(['(', ')']).split(", ").collect();
        let Some(at) = names.iter().position(|one| one == from && once.contains(from)) else {
            return;
        };

        let name = if *mutable { format!("mut {name}") } else { name.clone() };
        names[at] = &name;
        *item = match names.as_slice() {
            [one] => (*one).to_owned(),
            all => format!("({})", all.join(", ")),
        };
        body.remove(0);
    }
}
