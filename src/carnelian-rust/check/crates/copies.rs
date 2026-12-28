//! Values of crates that nobody can copy.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind};
use crate::types::builtins::Function;

impl Checker {
    /// Checks that these lines, and the blocks below them, need no copy of what has none.
    pub fn need_no_copy(&mut self, lines: &[Stmt]) {
        for line in lines {
            let mut kept: Vec<&Expr> = Vec::new();
            if let StmtKind::Set { value, .. } = &line.kind {
                kept.push(value);
            }
            for value in line.values() {
                value.walk(&mut |one| kept.extend(kept_by(one)));
            }

            for value in kept {
                self.need_not_copy(value);
            }
            line.blocks().into_iter().for_each(|block| self.need_no_copy(block));
        }
    }

    /// Checks one value that somebody keeps.
    fn need_not_copy(&mut self, value: &Expr) {
        let is_new = |root: usize| self.vars[root].role == Role::Waiting;
        let Some(one) = value.ty.foreign().filter(|one| !one.is_clone) else {
            return;
        };
        if !value.is_place() || value.root().is_some_and(is_new) {
            return;
        }

        let message = format!("a `{}` cannot be copied, and this would be a second", one.name());
        let write = "if x is not None:".to_owned();
        self.wrong_type(value.span, message, "use the name that it has", write);
    }
}

/// The parts of a value that it keeps, so that they are copied when they belong to somebody else.
fn kept_by(value: &Expr) -> Vec<&Expr> {
    match &value.kind {
        ExprKind::Choice { yes, no, .. } => vec![yes, no],
        ExprKind::Give(inner) | ExprKind::Some(inner) => vec![inner],
        ExprKind::Hold { value, .. } => vec![value],
        ExprKind::Builtin { function: Function::Clone, args } => args.iter().collect(),
        _ => vec![],
    }
}
