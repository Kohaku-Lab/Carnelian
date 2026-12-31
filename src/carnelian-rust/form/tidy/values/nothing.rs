//! `None` right where a function takes it.

use std::collections::HashSet;

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, times, values_in};

/// Gives `None` to functions without a name for it. `typed` are the names of classes whose parameters say what
/// is missing there.
pub fn nothing(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, typed: &HashSet<String>) {
    each_block(lines, &mut |lines| {
        let mut at = 0;
        while at < lines.len() {
            match gives_none(lines, at, temporary, typed) {
                true => {
                    lines.remove(at);
                }
                false => at += 1,
            }
        }
    });
}

/// Puts the `None` of a line into the one call that takes it.
fn gives_none(
    lines: &mut [Stmt],
    at: usize,
    temporary: &HashSet<String>,
    typed: &HashSet<String>,
) -> bool {
    let (first, behind) = lines.split_at_mut(at + 1);
    let StmtKind::Let { mutable: false, name, value: Some(Expr::Name(none)), .. } = &first[at].kind
    else {
        return false;
    };
    if none != "None" || !temporary.contains(name) || times(behind, name) != 1 {
        return false;
    }

    let mut is_given = false;
    for value in behind.iter_mut().flat_map(|line| line.kind.values_mut()) {
        values_in(value, &mut |one| {
            let Expr::Call { function, args } = one else { return };
            let Some(class) = function.strip_suffix("::new") else { return };

            for arg in args.iter_mut().filter(|_| typed.contains(class)) {
                if matches!(arg, Expr::Name(one) if one == name) {
                    *arg = Expr::name("None");
                    is_given = true;
                }
            }
        });
    }
    is_given
}
