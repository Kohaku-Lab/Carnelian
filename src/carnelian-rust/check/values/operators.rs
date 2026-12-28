//! Operators and what they work with.

use crate::check::checker::Checker;
use crate::check::values::value::fitted;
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
        let ty = inner.ty.clone();
        (ExprKind::Negate(Box::new(inner)), ty)
    }

    /// Two values with an operator between them. An int beside a float becomes one.
    pub fn arithmetic(
        &mut self,
        op: tree::Op,
        left: &tree::Expr,
        right: &tree::Expr,
    ) -> (ExprKind, Type) {
        let left = self.number(left, op.mark());
        let right = self.number(right, op.mark());

        let ty = match (&left.ty, &right.ty) {
            (Type::Broken, _) | (_, Type::Broken) => Type::Broken,
            (Type::Int, Type::Int) => Type::Int,
            _ => Type::Float,
        };
        let left = Box::new(fitted(left, &ty));
        let right = Box::new(fitted(right, &ty));

        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// A value that has to be a number, because `mark` works with it.
    fn number(&mut self, value: &tree::Expr, mark: &str) -> Expr {
        let value = self.value(value);
        if value.ty.is_number() {
            return value;
        }

        let message = format!("`{mark}` works with int and float, and this is {}", value.ty);
        self.wrong(Kind::Type, value.span, message);
        self.broken_at(value.span)
    }
}
