//! Values of crates that nobody can copy.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind};
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Checks that these lines, and the blocks below them, need no copy of what has none.
    pub fn need_no_copy(&mut self, lines: &[Stmt]) {
        if self.by_steps {
            return;
        }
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

    /// The name of a type whose values nobody can copy, or nothing for others.
    pub fn never_copied(&self, ty: &Type) -> Option<String> {
        match ty.bare() {
            Type::Rust(one) if !one.is_clone => Some(one.name().to_owned()),
            Type::Param(one) if one.can.stays => Some(one.name.clone()),
            _ => None,
        }
    }

    /// Checks one value that somebody keeps.
    fn need_not_copy(&mut self, value: &Expr) {
        let is_new = |root: usize| self.vars[root].role == Role::Waiting;
        let Some(name) = self.never_copied(&value.ty) else {
            return;
        };
        let is_gone = self.handed_on.contains(&value.span.start);
        if is_gone || !value.is_place() || value.root().is_some_and(is_new) {
            return;
        }

        let message = format!("a `{}` cannot be copied, and this would be a second", name);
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
