//! Any value.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A value with its type.
    pub fn value(&mut self, value: &tree::Expr) -> Expr {
        let span = value.span;

        let (kind, ty) = match &value.kind {
            tree::ExprKind::Int(digits) => self.int(digits, span),
            tree::ExprKind::Name(name) => self.name(name, span),
            tree::ExprKind::Negate(inner) => self.negated(inner, span),
            tree::ExprKind::Binary { op, left, right } => self.arithmetic(*op, left, right),
            tree::ExprKind::Call { callee, args } => self.call(callee, args, span),
        };

        Expr { kind, ty, span }
    }

    /// What stands for a value that is wrong.
    pub fn broken(&self) -> (ExprKind, Type) {
        (ExprKind::Broken, Type::Broken)
    }
}
