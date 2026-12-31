//! One handle for lines that look into the same constant.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::borrows::together::opens;
use crate::form::tidy::going::{each_value, rename, times};

/// Takes a constant once where two lines take the same handle to it, only to look into that.
pub fn same_constant(lines: &mut Vec<Stmt>) {
    let mut at = 1;
    while at < lines.len() {
        let earlier = lines[..at].iter().find_map(|line| {
            let (name, value) = constant(line)?;
            (value == constant(&lines[at])?.1).then(|| name.clone())
        });

        let (Some(first), Some((name, _))) = (earlier, constant(&lines[at])) else {
            at += 1;
            continue;
        };
        let name = name.clone();
        if !only_opened(&lines[at + 1..], &name) || !only_opened(lines, &first) {
            at += 1;
            continue;
        }

        lines.remove(at);
        rename(&mut lines[at..], &name, &first);
    }
}

/// The name that a line gives to a handle of a constant, and how it gets that.
fn constant(line: &Stmt) -> Option<(&String, String)> {
    let StmtKind::Let { mutable: false, name, value: Some(value), .. } = &line.kind else {
        return None;
    };

    let is_kept = match value {
        Expr::Method { on, name, args } => {
            name == "with"
                && matches!(&**on, Expr::Name(_))
                && matches!(args.as_slice(), [Expr::Closure { value, .. }]
                    if matches!(&**value, Expr::Method { name, .. } if name == "clone"))
        }
        _ => false,
    };

    is_kept.then(|| (name, format!("{value:?}")))
}

/// Whether lines say a name only to look into what it stands for.
fn only_opened(lines: &[Stmt], name: &str) -> bool {
    let own = lines.iter().filter(|line| constant(line).is_some_and(|(one, _)| one == name));
    times(lines, name) == opened(lines, name) + own.count()
}

/// How often lines open something to look at it.
fn opened(lines: &[Stmt], name: &str) -> usize {
    let mut count = 0;
    for line in lines {
        let mut line = line.clone();
        each_value(std::slice::from_mut(&mut line), &mut |one| {
            count += usize::from(opens(one).is_some_and(|of| of == name));
        });
    }
    count
}
