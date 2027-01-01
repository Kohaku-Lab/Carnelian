//! Source arithmetic and machine positions use different integer contracts.

use super::storage::at_width;
use crate::check::checker::Checker;
use crate::check::values::{as_it_is, fitted, widened};
use crate::program::{Expr, ExprKind, Op};
use crate::types::builtins::{Function, Method};
use crate::types::{Floats, Integers, Size, Type};

impl Checker {
    /// Integer calculations use the project width. Counts are positions, not operands.
    pub(super) fn operands(&self, op: Op, left: Expr, right: Expr) -> (Expr, Expr) {
        if self.numbers.int != Some(Integers::Big) {
            return (left, right);
        }
        let repeated = |ty: &Type| matches!(ty, Type::Str | Type::Bytes | Type::List(_));
        if op == Op::Multiply && repeated(&left.ty) {
            return (left, self.position(right));
        }
        if op == Op::Multiply && repeated(&right.ty) {
            return (self.position(left), right);
        }

        if matches!(left.ty, Type::Int | Type::BigInt)
            && matches!(right.ty, Type::Int | Type::BigInt)
        {
            let left = fitted(left, &Type::BigInt);
            if op == Op::Right && right.ty == Type::BigInt {
                return (left, self.bound(right));
            }
            if matches!(op, Op::Power | Op::Left | Op::Right) {
                return (left, self.position(right));
            }
            return (left, fitted(right, &Type::BigInt));
        }
        (left, right)
    }

    /// Explicit sized conversions beside a bigint still have their numeric value.
    pub fn numeric_pair(&self, left: Expr, right: Expr) -> (Expr, Expr) {
        if left.ty == Type::BigInt || right.ty == Type::BigInt {
            return (widened(left), widened(right));
        }
        (left, right)
    }

    /// An implicit zero for a range or an enumeration.
    pub fn counting_start(&self, ty: &Type, span: crate::source::Span) -> Option<Expr> {
        let zero = Expr { kind: ExprKind::Int(0), ty: Type::Int, span };
        (*ty != Type::Int).then(|| fitted(zero, ty))
    }

    /// The source result before it goes into a field, argument or enclosing calculation.
    pub(in crate::check) fn numeric_result(&mut self, value: Expr, wanted: Option<&Type>) -> Expr {
        if !matches!(value.ty, Type::Int | Type::Float) {
            return value;
        }
        let chosen = match value.ty {
            Type::Int => self.numbers.integer(),
            _ => self.numbers.floating(),
        };
        if chosen == value.ty || !produces_number(&value, wanted) {
            return value;
        }

        match chosen {
            Type::BigInt => fitted(value, &Type::BigInt),
            Type::Sized(Size::F32) if matches!(value.kind, ExprKind::Arithmetic { .. }) => {
                Expr { ty: chosen, ..value }
            }
            Type::Sized(size) => {
                if !self.has_room(&value, size) {
                    return self.broken_at(value.span);
                }
                at_width(value, size)
            }
            _ => value,
        }
    }

    /// The type inferred for an unannotated name or element keeps its source precision.
    pub fn stored_default(&self, value: Expr) -> Expr {
        if let ExprKind::Widened(inner) = &value.kind {
            let typ = &inner.ty;
            if (*typ == Type::Sized(Size::I32) && self.numbers.int == Some(Integers::I32))
                || (*typ == Type::Sized(Size::F32) && self.numbers.float == Some(Floats::F32))
            {
                return as_it_is(value);
            }
        }
        value
    }

    /// A value in an ordinary inferred element slot or an explicitly typed one.
    pub fn element_value(
        &mut self,
        item: &crate::syntax::tree::Expr,
        wanted: Option<&Type>,
    ) -> Expr {
        let made = self.value_as(item, wanted);
        if wanted.is_none() {
            self.stored_default(made)
        } else {
            made
        }
    }

    /// A position beyond every addressable endpoint is equivalent to the extreme bound.
    pub fn bound(&self, value: Expr) -> Expr {
        if value.ty != Type::BigInt {
            return widened(value);
        }
        let span = value.span;
        Expr { kind: ExprKind::Widened(Box::new(value)), ty: Type::Int, span }
    }

    /// A checked machine word where a list, slice or native operation needs one.
    pub fn position(&self, value: Expr) -> Expr {
        if value.ty == Type::BigInt && self.numbers.int == Some(Integers::Big) {
            return converted(value, Function::Int, Type::Int);
        }
        widened(value)
    }
}

/// A numeric conversion with a single input evaluation.
pub(in crate::check::values) fn converted(value: Expr, function: Function, ty: Type) -> Expr {
    let span = value.span;
    let kind = ExprKind::Builtin { function, args: vec![value] };
    Expr { kind, ty, span }
}

/// A declaration from another package already chose its own numeric representation.
fn produces_number(value: &Expr, wanted: Option<&Type>) -> bool {
    match &value.kind {
        ExprKind::Int(_) | ExprKind::Float(_) => {
            !matches!(wanted, Some(Type::Sized(_) | Type::Int | Type::Float | Type::BigInt))
        }
        ExprKind::Arithmetic { left, right, .. } => {
            !wider(left, &value.ty) && !wider(right, &value.ty)
        }
        ExprKind::Negate(inner) => !wider(inner, &value.ty),
        ExprKind::Index { of, .. } => of.ty == Type::Bytes,

        ExprKind::Method { method, .. } => {
            matches!(method, Method::Count | Method::Find | Method::Index)
        }
        ExprKind::Builtin { function, .. } => {
            use Function::*;
            matches!(function, Len | Ord | Round | Pow | Sum | Abs | Int | Float | Max | Min)
        }
        _ => false,
    }
}

/// Explicitly wider operands select wider arithmetic.
fn wider(value: &Expr, result: &Type) -> bool {
    let ExprKind::Widened(inner) = &value.kind else {
        return &value.ty == result
            && matches!(value.kind, ExprKind::Arithmetic { .. } | ExprKind::Negate(_));
    };
    match result {
        Type::Int => {
            matches!(inner.ty, Type::Sized(Size::I64 | Size::U32 | Size::U64 | Size::Usize))
        }
        Type::Float => inner.ty == Type::Sized(Size::F64),
        _ => false,
    }
}
