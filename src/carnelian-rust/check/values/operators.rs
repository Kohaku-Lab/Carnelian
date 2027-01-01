//! Operators and what they work with.

use crate::check::checker::Checker;
use crate::check::special::BOTH;
use crate::check::values::calls::widened;
use crate::check::values::fitting::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree::{self, Op};
use crate::types::{Size, Type};

impl Checker {
    /// A value with a `-` before it. The sign of a number belongs to its digits.
    pub fn negated(
        &mut self,
        inner: &tree::Expr,
        span: Span,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        if let tree::ExprKind::Int(digits) = &inner.kind {
            return self.int(&format!("-{digits}"), span, wanted);
        }
        if let tree::ExprKind::Float(digits) = &inner.kind {
            return self.float(&format!("-{digits}"), span);
        }

        let narrow = wanted.filter(|ty| matches!(ty, Type::Sized(Size::F32)));
        let inner = self.value_as(inner, narrow);
        if inner.ty == Type::Sized(Size::F32) {
            return (ExprKind::Negate(Box::new(inner)), Type::Sized(Size::F32));
        }
        if let Some(one) = self.special(&inner, "__neg__", Vec::new(), span) {
            return (one.kind, one.ty);
        }

        if matches!(inner.ty, Type::Rust(_)) {
            if let Some(ty) = self.rust_negative(&inner.ty) {
                self.hands_on(&inner, span.end);
                return (ExprKind::Negate(Box::new(inner)), ty);
            }
        }
        let inner = self.number(inner, "-");
        let ty = inner.ty.clone();
        (ExprKind::Negate(Box::new(inner)), ty)
    }

    /// Two values with an operator between them.
    pub fn binary(
        &mut self,
        op: tree::Op,
        left: &tree::Expr,
        right: &tree::Expr,
        span: Span,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        let list = wanted.filter(|ty| op == tree::Op::Multiply && matches!(ty, Type::List(_)));
        let left = self.value_as(left, list);

        // An empty collection beside another holds the same.
        let is_many = matches!(left.ty, Type::List(_) | Type::Set(_) | Type::Dict(..));
        let wanted = (is_many && !self.awaits_type(&left)).then_some(&left.ty);
        let right = self.value_as(right, wanted.or(list));
        if op == tree::Op::Add && matches!(left.ty, Type::List(_)) {
            self.infer_collection(&left, &right.ty, span);
            self.infer_collection(&right, &left.ty, span);
        }

        if op == Op::Add {
            if let Some(t) = [&left, &right].iter().find(|e| e.ty.template_item().is_some()) {
                self.template_not_text(t.span);
                return self.broken();
            }
        }
        if op == Op::Remainder && left.ty == Type::Str {
            let msg = "text formatting with `%` is not used".to_owned();
            self.wrong_type(span, msg, "use an f-string instead", "f\"...\"".to_owned());
            return self.broken();
        }
        self.calculated(op, left, right, span)
    }

    /// The result of an operator. An int beside a float becomes one.
    pub fn calculated(&mut self, op: Op, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let (left, right) = (widened(left), widened(right));
        if let Some((_, name)) = BOTH.iter().find(|(one, _)| *one == op) {
            if let Some(one) = self.special(&left, name, vec![right.clone()], span) {
                return (one.kind, one.ty);
            }
        }

        let ty = match (op, &left.ty, &right.ty) {
            (_, Type::Broken, _) | (_, _, Type::Broken) => return self.broken(),
            (_, Type::Rust(_), _) | (_, _, Type::Rust(_)) => {
                return self.crate_operation(op, left, right, span)
            }
            (_, Type::Distinct(_, base), _) | (_, _, Type::Distinct(_, base)) => {
                return self.distinct_operands(op, &left.ty, &right.ty, base, span);
            }

            (_, Type::Dict(..), _) | (_, _, Type::Dict(..)) => {
                return self.of_dicts(op, left, right, span)
            }
            (_, Type::Set(_), _) | (_, _, Type::Set(_)) => {
                return self.of_sets(op, left, right, span)
            }
            (_, Type::BigInt, _) | (_, _, Type::BigInt) => {
                return self.big_arithmetic(op, left, right, span);
            }

            (Op::Either | Op::Both | Op::Differ | Op::Left | Op::Right, _, _) => {
                return self.of_bits(op, left, right)
            }
            (Op::Add, Type::Str | Type::Bytes | Type::List(_) | Type::Tuple(_), _) => {
                return self.joined(left, right, span)
            }

            (Op::Multiply, Type::Str | Type::List(_) | Type::Bytes, Type::Int) => {
                return self.repeats(left, right)
            }
            (Op::Multiply, Type::Int, Type::Str | Type::List(_) | Type::Bytes) => {
                return self.repeats(right, left)
            }

            // The parts of a division stay ints, so that the result is as near as it can be.
            (Op::Divide, Type::Int, Type::Int) => Type::Float,
            (_, Type::Int, Type::Int) => Type::Int,
            _ => Type::Float,
        };

        self.of_numbers(op, left, right, ty)
    }

    /// The conversion needed before arithmetic on distinct values.
    fn distinct_operands(
        &mut self,
        op: tree::Op,
        left: &Type,
        right: &Type,
        base: &Type,
        span: Span,
    ) -> (ExprKind, Type) {
        let message = format!("`{}` cannot combine {left} and {right}", op.mark());
        let write = format!("{}(...)", base.widened());
        self.wrong_type(span, message, "take the value first", write);
        self.broken()
    }

    /// Promotes integers before arithmetic, keeping counts as machine integers.
    fn big_arithmetic(&mut self, op: Op, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let bits = matches!(op, Op::Either | Op::Both | Op::Differ | Op::Left | Op::Right);
        let floating = left.ty == Type::Float || right.ty == Type::Float;
        if floating && !bits {
            return self.of_numbers(op, left, right, Type::Float);
        }

        let count = matches!(op, Op::Power | Op::Left | Op::Right);
        if count && right.ty != Type::Int {
            let message = format!("`{}` needs an int on the right", op.mark());
            self.wrong_type(span, message, "convert the count", "int(...)".to_owned());
            return self.broken();
        }
        if floating || !left.ty.is_number() || !right.ty.is_number() {
            let message = format!("`{}` cannot combine {} and {}", op.mark(), left.ty, right.ty);
            self.wrong(Kind::Type, span, message);
            return self.broken();
        }

        let left = Box::new(fitted(left, &Type::BigInt));
        let right = Box::new(if count { right } else { fitted(right, &Type::BigInt) });
        let ty = if op == Op::Divide { Type::Float } else { Type::BigInt };
        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// Arithmetic on two ints or floats.
    fn of_numbers(&mut self, op: tree::Op, left: Expr, right: Expr, ty: Type) -> (ExprKind, Type) {
        let left = self.number(left, op.mark());
        let right = self.number(right, op.mark());
        if left.ty == Type::Broken || right.ty == Type::Broken {
            return self.broken();
        }

        let is_of_ints = left.ty == Type::Int && right.ty == Type::Int;
        let fit = |one| if is_of_ints { one } else { fitted(one, &ty) };
        let (left, right) = (Box::new(fit(left)), Box::new(fit(right)));
        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// Two dicts combined with `|`; the second wins where both have a key.
    fn of_dicts(&mut self, op: tree::Op, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let ty = left.ty.clone();
        if op != tree::Op::Either || !ty.takes(&right.ty) {
            let message = format!("`{}` does not work with {ty} and {}", op.mark(), right.ty);
            self.wrong_type(span, message, "what two dicts can do", "a | b".to_owned());
            return self.broken();
        }
        let (left, right) = (Box::new(left), Box::new(right));
        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// What two sets have together, in common, or not in common.
    fn of_sets(&mut self, op: tree::Op, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let ty = left.ty.clone();
        let is_for_sets =
            matches!(op, tree::Op::Either | tree::Op::Both | tree::Op::Differ | tree::Op::Subtract);

        if !is_for_sets || !ty.takes(&right.ty) {
            let message = format!("`{}` does not work with {ty} and {}", op.mark(), right.ty);
            let write = "a | b, a & b, a - b".to_owned();
            self.wrong_type(span, message, "what two sets can do", write);
            return self.broken();
        }
        let (left, right) = (Box::new(left), Box::new(right));
        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// The bits of two ints.
    fn of_bits(&mut self, op: tree::Op, left: Expr, right: Expr) -> (ExprKind, Type) {
        let wrong = [&left, &right].into_iter().find(|one| one.ty != Type::Int);
        if let Some(one) = wrong {
            let message = format!("`{}` works with two ints or two sets", op.mark());
            self.wrong(Kind::Type, one.span, format!("{message}, and this is {}", one.ty));
            return self.broken();
        }

        let (left, right) = (Box::new(left), Box::new(right));
        (ExprKind::Arithmetic { op, left, right }, Type::Int)
    }

    /// Two texts or two lists, one behind the other.
    fn joined(&mut self, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let ty = left.ty.clone();
        if matches!(ty, Type::Tuple(_)) && matches!(right.ty, Type::Tuple(_)) {
            let msg = "joining tuples with `+` is not supported yet".to_owned();
            self.wrong_type(span, msg, "build a new tuple", "(a[0], b[0])".to_owned());
            return self.broken();
        }

        if let Some(one) = [&left, &right].into_iter().find(|one| *one.ty.bare() != one.ty) {
            self.may_be_none(&one.clone(), &format!("and `+` joins it to {}", ty.bare()));
            return self.broken();
        }
        if !ty.takes(&right.ty) {
            let message = format!("`+` cannot join {ty} and {}", right.ty);
            match ty == Type::Str && right.ty.has_text() {
                true => self.wrong_type(span, message, "write it as text", "str(...)".to_owned()),
                false => self.wrong(Kind::Type, span, message),
            }
            return self.broken();
        }

        (ExprKind::Join { left: Box::new(left), right: Box::new(right) }, ty)
    }

    /// A text or a list, several times behind each other.
    fn repeats(&mut self, of: Expr, times: Expr) -> (ExprKind, Type) {
        let ty = of.ty.clone();

        let missing = matches!(&of.kind, ExprKind::List(items) if items.iter().all(|one| matches!(one.kind, ExprKind::Nothing)));
        if !missing && matches!(&ty, Type::List(item) if item.can_change()) {
            let message = "every item would be one and the same".to_owned();
            let write = "[... for _ in range(n)]".to_owned();
            self.wrong_type(of.span, message, "make each of them anew", write);
        }
        (ExprKind::Repeat { of: Box::new(of), times: Box::new(times) }, ty)
    }

    /// A value that has to be a number, because `mark` works with it.
    fn number(&mut self, value: Expr, mark: &str) -> Expr {
        if value.ty.is_number() {
            return value;
        }

        match value.ty.bare().is_number() {
            true => self.may_be_none(&value, &format!("and `{mark}` works with a number")),
            false => {
                let ty = &value.ty;
                let message = format!("`{mark}` works with int and float, and this is {ty}");

                if let Some(write) = self.union_hint(&value, Type::is_number) {
                    self.wrong_type(value.span, message, "check its type first", write);
                } else {
                    self.wrong(Kind::Type, value.span, message);
                }
            }
        }
        self.broken_at(value.span)
    }
}
