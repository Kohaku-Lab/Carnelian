//! Source arithmetic and machine positions use different integer contracts.

use super::storage::at_width;
use crate::check::checker::Checker;
use crate::check::values::{as_it_is, fitted, widened};
use crate::program::{Expr, ExprKind, Op};
use crate::source::Span;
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
    pub fn counting_start(&self, ty: &Type, span: Span) -> Option<Expr> {
        let zero = Expr { kind: ExprKind::Int(0), ty: Type::Int, span };
        (*ty != Type::Int).then(|| fitted(zero, ty))
    }

    /// The two types before a numeric operation introduces any temporary conversions.
    pub fn input_types(&self, a: &Expr, b: &Expr) -> [Type; 2] {
        [stored_type(a).clone(), stored_type(b).clone()]
    }

    /// A calculation with its precision fixed before a surrounding expression can read it.
    pub fn arithmetic(&mut self, op: Op, a: Expr, b: Expr, span: Span) -> (ExprKind, Type) {
        if !self.numbers.narrow() {
            return self.calculated(op, a, b, span);
        }
        let types = self.input_types(&a, &b);
        let (kind, ty) = self.calculated(op, a, b, span);
        if !matches!(kind, ExprKind::Arithmetic { .. }) {
            return (kind, ty);
        }

        let count = ty == Type::Int && matches!(op, Op::Left | Op::Right | Op::Power);
        let inputs = if count { &types[..1] } else { &types[..] };
        let made = self.worked(Expr { kind, ty, span }, inputs);
        (made.kind, made.ty)
    }

    /// A checked integral step or a floating-point step rounded to its own precision.
    pub fn worked(&self, value: Expr, inputs: &[Type]) -> Expr {
        let ty = self.numbers.working(&value.ty, inputs.iter());
        if ty == value.ty {
            return value;
        }
        match ty {
            Type::Sized(Size::F32) => Expr { ty, ..value },
            Type::Sized(size) => at_width(value, size),
            _ => value,
        }
    }

    /// The concrete type given by a literal, scalar builtin or unary operator.
    pub(in crate::check) fn numeric_result(&mut self, value: Expr, wanted: Option<&Type>) -> Expr {
        if !matches!(value.ty, Type::Int | Type::Float) {
            return self.native_width(value, wanted);
        }
        let chosen = match &value.kind {
            ExprKind::Negate(one) => self.numbers.working(&value.ty, [stored_type(one)]),
            ExprKind::Builtin { function, args } => self.builtin_width(*function, args, &value.ty),
            _ if unqualified(&value, wanted) => self.numbers.working(&value.ty, []),
            _ => value.ty.clone(),
        };

        if chosen == value.ty {
            return self.native_width(value, wanted);
        }
        match chosen {
            Type::BigInt if rounded_float(&value) => Expr { ty: chosen, ..value },
            Type::BigInt => fitted(value, &Type::BigInt),
            Type::Sized(size) if self.has_room(&value, size) => at_width(value, size),
            Type::Sized(_) => self.broken_at(value.span),
            _ => value,
        }
    }

    /// A native word produced by wider arithmetic fits an explicitly wide destination.
    fn native_width(&self, value: Expr, wanted: Option<&Type>) -> Expr {
        if wanted == Some(&value.ty) {
            return value;
        }
        match (value.ty.widened(), wanted) {
            (Type::Int, Some(Type::Sized(Size::I64)))
                if self.numbers.int == Some(Integers::I32) =>
            {
                at_width(widened(value), Size::I64)
            }

            (Type::Float, Some(Type::Sized(Size::F64)))
                if self.numbers.float == Some(Floats::F32) =>
            {
                at_width(widened(value), Size::F64)
            }
            _ => value,
        }
    }

    /// Precision depends on the values being combined, not on counts, digits or positions.
    fn builtin_width(&self, function: Function, args: &[Expr], result: &Type) -> Type {
        use Function::*;
        let inputs = match function {
            Len | Ord | Int | Float => &[][..],
            Round if args.len() == 1 && args[0].ty == Type::Float => &[],
            Abs | Round => &args[..1],
            Max | Min | Pow => args,
            _ => return result.clone(),
        };
        self.numbers.working(result, inputs.iter().map(stored_type))
    }

    /// The type inferred for an unannotated name or element keeps its source precision.
    pub fn stored_default(&self, value: Expr) -> Expr {
        let ty = stored_type(&value);
        if (*ty == Type::Sized(Size::I32) && self.numbers.int == Some(Integers::I32))
            || (*ty == Type::Sized(Size::F32) && self.numbers.float == Some(Floats::F32))
        {
            return as_it_is(value);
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

/// The source type before the implicit read into a machine register.
pub(in crate::check) fn stored_type(value: &Expr) -> &Type {
    match &value.kind {
        ExprKind::Widened(inner) => &inner.ty,
        _ => &value.ty,
    }
}

/// A numeric conversion with a single input evaluation.
pub(in crate::check::values) fn converted(value: Expr, function: Function, ty: Type) -> Expr {
    let span = value.span;
    let kind = ExprKind::Builtin { function, args: vec![value] };
    Expr { kind, ty, span }
}

/// A declaration from another package already chose its own numeric representation.
fn unqualified(value: &Expr, wanted: Option<&Type>) -> bool {
    match &value.kind {
        ExprKind::Int(_) | ExprKind::Float(_) => {
            !matches!(wanted, Some(Type::Sized(_) | Type::Int | Type::Float | Type::BigInt))
        }
        ExprKind::Index { of, .. } => of.ty == Type::Bytes,
        ExprKind::Method { method, .. } => {
            matches!(method, Method::Count | Method::Find | Method::Index)
        }
        _ => false,
    }
}

/// A float rounded to an unbounded integer must never pass through a machine word.
fn rounded_float(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::Builtin { function: Function::Round, args }
        if args.len() == 1 && args[0].ty == Type::Float)
}
