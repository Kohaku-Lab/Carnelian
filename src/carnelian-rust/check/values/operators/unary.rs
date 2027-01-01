//! Unary signs and bitwise complement.

use crate::check::checker::Checker;
use crate::check::values::calls::widened;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree::{self, Unary};
use crate::types::{Size, Type};

impl Checker {
    /// The built-in or class operation of a unary sign or complement.
    pub fn unary(
        &mut self,
        op: Unary,
        inner: &tree::Expr,
        span: Span,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        if op == Unary::Negative {
            if let tree::ExprKind::Int(digits) = &inner.kind {
                return self.int(&format!("-{digits}"), span, wanted);
            }
            if let tree::ExprKind::Float(digits) = &inner.kind {
                return self.float(&format!("-{digits}"), span, wanted);
            }
        }

        let target = wanted.filter(|ty| {
            matches!(ty, Type::Sized(Size::F32 | Size::F64))
                || op != Unary::Negative && matches!(ty, Type::BigInt)
        });
        let inner = self.value_as(inner, target);
        let method = match op {
            Unary::Negative => "__neg__",
            Unary::Positive => "__pos__",
            Unary::Invert => "__invert__",
        };

        if let Some(one) = self.special(&inner, method, Vec::new(), span) {
            return (one.kind, one.ty);
        }

        match op {
            Unary::Invert => self.inverted(widened(inner), span),
            Unary::Positive if matches!(inner.ty, Type::Sized(size) if size.is_float()) => {
                (inner.kind, inner.ty)
            }
            Unary::Positive => {
                let inner = self.number(widened(inner), "+");
                (inner.kind, inner.ty)
            }
            Unary::Negative => self.negated(inner, span),
        }
    }

    /// Negates a number or takes the operand of a Rust negation.
    fn negated(&mut self, inner: Expr, span: Span) -> (ExprKind, Type) {
        if matches!(inner.ty, Type::Sized(size) if size.is_float()) {
            let ty = inner.ty.clone();
            return (ExprKind::Negate(Box::new(inner)), ty);
        }
        if matches!(inner.ty, Type::Rust(_)) {
            if let Some(ty) = self.rust_negative(&inner.ty) {
                self.hands_on(&inner, span.end);
                return (ExprKind::Negate(Box::new(inner)), ty);
            }
        }

        let inner = self.number(widened(inner), "-");
        let ty = inner.ty.clone();
        (ExprKind::Negate(Box::new(inner)), ty)
    }

    /// Flipping every bit is exclusive-or with -1, at either integer precision.
    fn inverted(&mut self, inner: Expr, span: Span) -> (ExprKind, Type) {
        if let ExprKind::Int(n) = inner.kind {
            return (ExprKind::Int(!n), Type::Int);
        }
        if !matches!(inner.ty, Type::Int | Type::BigInt | Type::Broken) {
            let why = format!("`~` works with int or bigint, and this is {}", inner.ty);
            self.wrong(Kind::Type, inner.span, why);
            return self.broken();
        }
        let mask = Expr { kind: ExprKind::Int(-1), ty: Type::Int, span };
        let mask = crate::check::values::fitted(mask, &self.numbers.integer());
        self.arithmetic(tree::Op::Differ, inner, mask, span)
    }
}
