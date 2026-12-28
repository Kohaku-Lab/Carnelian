//! Operators and what they work with.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A value with a `-` before it. The sign of a number belongs to its digits.
    pub fn negated(&mut self, inner: &tree::Expr, span: Span) -> (ExprKind, Type) {
        if let tree::ExprKind::Int(digits) = &inner.kind {
            return self.int(&format!("-{digits}"), span);
        }

        let inner = self.number(inner, "-");
        (ExprKind::Negate(Box::new(inner)), Type::Int)
    }

    /// Two values with an operator between them.
    pub fn arithmetic(
        &mut self,
        op: tree::Op,
        left: &tree::Expr,
        right: &tree::Expr,
    ) -> (ExprKind, Type) {
        let left = Box::new(self.number(left, op.mark()));
        let right = Box::new(self.number(right, op.mark()));

        (ExprKind::Arithmetic { op, left, right }, Type::Int)
    }

    /// A value that has to be a number, because `mark` works with it.
    fn number(&mut self, value: &tree::Expr, mark: &str) -> Expr {
        let value = self.value(value);

        if !Type::Int.takes(&value.ty) {
            let message = format!("`{mark}` works with int, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
        }

        value
    }
}
