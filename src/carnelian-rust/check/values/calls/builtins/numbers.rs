//! Arithmetic functions and conversions that a class can define.

use crate::check::checker::Checker;
use crate::check::values::as_it_is;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Op, Piece, Spec};
use crate::source::Span;
use crate::types::builtins::Function;
use crate::types::Type;

/// The spelling of an integer-to-text call in a given base.
pub(super) fn base_call(code: char) -> &'static str {
    match code {
        'x' => "hex(integer)",
        'o' => "oct(integer)",
        _ => "bin(integer)",
    }
}

/// The value to hash, retaining integer widths even inside a tuple.
pub(super) fn hash_value(value: Expr) -> Expr {
    let mut value = as_it_is(value);
    if let ExprKind::Tuple(parts) = value.kind {
        let parts: Vec<_> = parts.into_iter().map(hash_value).collect();
        value.ty = Type::Tuple(parts.iter().map(|part| part.ty.clone()).collect());
        value.kind = ExprKind::Tuple(parts);
    }
    value
}

/// Whether `hash` knows a number for a value or each part of its tuple.
pub(super) fn has_number(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Tuple(parts) => parts.iter().all(has_number),
        _ if matches!(value.ty, Type::Distinct(..) | Type::Sized(_)) => value.ty.is_key(),
        _ => matches!(value.ty, Type::Int | Type::BigInt | Type::Bool | Type::Str | Type::Bytes),
    }
}

impl Checker {
    /// The operation that a class supplies for a conversion, if it has one.
    pub(super) fn conversion(
        &mut self,
        function: Function,
        args: &[Expr],
        span: Span,
    ) -> Option<Expr> {
        let [arg] = args else { return None };
        let name = match function {
            Function::Int => "__int__",
            Function::Float => "__float__",
            Function::Abs => "__abs__",
            Function::Len => "__len__",
            Function::Bool => return Some(self.truth(arg.clone())),
            _ => return None,
        };
        self.special(arg, name, Vec::new(), span)
    }

    /// The same field as in a formatted text with a base prefix.
    pub(super) fn base_text(
        &mut self,
        code: char,
        input: &crate::syntax::tree::Expr,
    ) -> (ExprKind, Type) {
        let value = self.value(input);
        if !matches!(value.ty, Type::Int | Type::BigInt | Type::Broken) {
            let name = Function::Base(code).name();
            let message = format!("`{name}` takes an integer, not {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
            return self.broken();
        }

        let spec = Spec { alternate: true, radix: Some(code), ..Spec::default() };
        let piece = Piece::Value { value, spec: Box::new(spec), sizes: vec![] };
        (ExprKind::Format(vec![piece]), Type::Str)
    }

    /// A specified base describes the digits of a text, not a numeric conversion.
    pub(super) fn digits_in(&mut self, value: &crate::syntax::tree::Expr) -> Expr {
        self.expected(value, &Type::Str, |ty| {
            format!("`int` with a base reads text, not {ty}; use `int(x)` for a number")
        })
    }

    /// The numeric items given to `sum`, widened before addition.
    pub(super) fn sum_items(&mut self, value: &crate::syntax::tree::Expr) -> Expr {
        let list = self.as_list(value);
        self.all_widened(list)
    }

    /// The quotient and remainder with each operand evaluated exactly once.
    pub(super) fn divmod(&mut self, a: Expr, b: Expr, span: Span) -> (ExprKind, Type) {
        for arg in [&a, &b] {
            if !arg.ty.is_number() {
                self.wrong(
                    Kind::Type,
                    arg.span,
                    format!("`divmod` takes two numbers, not {}", arg.ty),
                );
                return self.broken();
            }
        }

        self.once("dividend", a, |checker, a| {
            let (kind, ty) = checker.once("divisor", b, |checker, b| {
                let parts = [Op::FloorDivide, Op::Remainder].map(|op| {
                    let (kind, ty) = checker.calculated(op, a.clone(), b.clone(), span);
                    Expr { kind, ty, span }
                });
                let ty = Type::Tuple(parts.iter().map(|one| one.ty.clone()).collect());
                Expr { kind: ExprKind::Tuple(parts.into()), ty, span }
            });
            Expr { kind, ty, span }
        })
    }
}
