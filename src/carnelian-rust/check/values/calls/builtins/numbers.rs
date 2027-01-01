//! Arithmetic functions and conversions that a class can define.

use crate::check::checker::Checker;
use crate::check::values::as_it_is;
use crate::check::values::calls::sizes::range_integer;
use crate::check::values::calls::widened;
use crate::check::values::operators::{at_width, pair_width};
use crate::diagnostics::Kind;
use crate::program::{Comprehension, Expr, ExprKind, Op, Piece, Source, Spec};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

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
    /// A length does not consume a source or skip the evaluation of tuple components.
    pub(super) fn length(&mut self, input: &tree::Expr, span: Span) -> (ExprKind, Type) {
        if let Some(args) = self.coordinates(input) {
            let kind = ExprKind::Builtin { function: Function::Len, args };
            return (kind, self.numbers.integer().widened().clone());
        }

        let value = self.value(input);
        if let Some(one) = self.special(&value, "__len__", Vec::new(), span) {
            return (one.kind, one.ty);
        }

        let args = match &value.ty {
            Type::Tuple(parts) => {
                let kind = ExprKind::Int(parts.len() as i64);
                vec![value, Expr { kind, ty: Type::Int, span }]
            }
            Type::List(_) | Type::Dict(..) | Type::Set(_) | Type::Str | Type::Bytes => vec![value],
            Type::Broken => return self.broken(),

            ty => {
                let message = format!(
                    "`len` counts a collection, text, bytes or a range, and this is {}",
                    self.numbers.shown(ty)
                );
                if self.has_length_method(ty) {
                    let write = format!("{}.len()", crate::syntax::write_value(input));
                    self.wrong_type(span, message, "call the Rust method", write);
                } else {
                    self.wrong(Kind::Type, input.span, message);
                }
                return self.broken();
            }
        };
        (ExprKind::Builtin { function: Function::Len, args }, Type::Int)
    }

    /// A range has three checked coordinates, even when the start or step is implicit.
    pub(in crate::check::values) fn coordinates(
        &mut self,
        input: &tree::Expr,
    ) -> Option<Vec<Expr>> {
        let tree::ExprKind::Call { callee, args } = &input.kind else { return None };
        let tree::ExprKind::Name(name) = &callee.kind else { return None };
        if self.builtin_named(name) != Some(Function::Range)
            || args.iter().any(|a| a.name.is_some())
        {
            return None;
        }
        let Source::Range { from, to, step } = self.range(input, args).0 else { return None };

        let ty = self.numbers.integer();
        let number = |n| {
            let value = Expr { kind: ExprKind::Int(n), ty: Type::Int, span: input.span };
            crate::check::values::fitted(value, &ty)
        };

        let start = from.map_or_else(|| number(0), |x| *x);
        let step = step.map_or_else(|| number(1), |x| *x);
        Some(vec![start, *to, step])
    }

    /// Direct range membership, with the needle evaluated before the three coordinates.
    pub(in crate::check::values) fn in_range(
        &mut self,
        item: Expr,
        mut args: Vec<Expr>,
        negate: bool,
        span: Span,
    ) -> ExprKind {
        if !matches!(item.ty.widened(), Type::Int | Type::BigInt) {
            self.wrong(Kind::Type, item.span, "membership in a range needs an integer");
            return ExprKind::Broken;
        }
        args.insert(0, as_it_is(item));
        let big = args.iter().any(|v| v.ty == Type::BigInt);
        if big {
            args = args.into_iter().map(range_integer).collect();
        }

        let kind = ExprKind::Builtin { function: Function::InRange { big }, args };
        if negate {
            let test = Expr { kind, ty: Type::Bool, span };
            return ExprKind::Not(Box::new(test));
        }
        kind
    }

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
            Function::Bool => return Some(self.truth(arg.clone())),
            Function::Repr => return self.as_repr(arg),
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
        let value = crate::check::values::stored_numbers(self.value(input));
        if !matches!(value.ty.widened(), Type::Int | Type::BigInt | Type::Broken) {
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

    /// The clauses of a generator or a walk over an evaluated source.
    pub fn input_items(&mut self, input: &tree::Expr) -> Option<(crate::program::Each, Expr)> {
        if let tree::ExprKind::Generator(one) = &input.kind {
            let (kind, _) = self.comprehension(one, None, input.span);
            let ExprKind::Comprehension(made) = kind else { return None };
            return Some((made.each, made.element));
        }
        let (source, part) = self.source(input);
        Some(self.every_item(source, &part, input.span))
    }

    /// The seed and each element of a running sum have the accumulator's width.
    fn summand(value: Expr, result: &Type) -> Expr {
        let Type::Sized(width) = result else { return value };
        let value = as_it_is(value);
        if value.ty == *result {
            value
        } else {
            at_width(widened(value), *width)
        }
    }

    /// A sum uses the common numeric type of its seed and each item.
    pub(super) fn seeded_sum(
        &mut self,
        input: &tree::Expr,
        start: Option<&tree::Expr>,
    ) -> (ExprKind, Type) {
        let empty = matches!(&input.kind, tree::ExprKind::List(items) if items.is_empty());
        let items = (!empty).then(|| self.input_items(input));
        let start = match start {
            Some(value) => widened(self.value(value)),
            None => {
                let zero = Expr { kind: ExprKind::Int(0), ty: Type::Int, span: input.span };
                widened(self.fit(zero, &self.numbers.integer()))
            }
        };

        if !start.ty.is_number() {
            self.wrong(Kind::Type, start.span, "the starting value of `sum` must be a number");
            return self.broken();
        }
        let Some(Some((each, item))) = items else { return (start.kind, start.ty) };
        let item = widened(item);

        if !item.ty.is_number() {
            self.wrong(Kind::Type, item.span, "`sum` adds numbers");
            return self.broken();
        }
        let inputs = self.input_types(&start, &item);
        let (kind, ty) = self.calculated(Op::Add, start, item, input.span);
        let ExprKind::Arithmetic { left, right, .. } = kind else { return self.broken() };

        let ty = self.numbers.working(&ty, &inputs);
        let element = Self::summand(*right, &ty);
        let seed = Self::summand(*left, &ty);
        let made = Comprehension { together: false, each, element };
        let list = Type::List(Box::new(ty.clone()));
        let kind = ExprKind::Comprehension(Box::new(made));
        let args = vec![Expr { kind, ty: list, span: input.span }, seed];
        (ExprKind::Builtin { function: Function::Sum, args }, ty)
    }

    /// The numeric items given to `sum`, widened before addition.
    pub(super) fn sum_items(&mut self, value: &crate::syntax::tree::Expr) -> Expr {
        let list = self.as_list(value);
        self.all_widened(list)
    }

    /// An integer power with a modulus. Any arbitrary-size operand widens all three.
    pub(super) fn modular_power(&mut self, args: Vec<Expr>) -> (ExprKind, Type) {
        let mut ty = Type::Int;
        for arg in &args {
            match arg.ty {
                Type::Int => {}
                Type::BigInt => ty = Type::BigInt,
                Type::Broken => return self.broken(),
                _ => {
                    self.wrong(Kind::Type, arg.span, "`pow` with a modulus takes only integers");
                    return self.broken();
                }
            }
        }

        let args = args.into_iter().map(|arg| self.fit(arg, &ty)).collect();
        (ExprKind::Builtin { function: Function::Pow, args }, ty)
    }

    /// The quotient and remainder with each operand evaluated exactly once.
    pub(super) fn divmod(
        &mut self,
        a: Expr,
        b: Expr,
        span: Span,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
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

        let inputs = self.input_types(&a, &b);
        let width = pair_width(&a, &b, wanted);
        self.once("dividend", a, |checker, a| {
            let (kind, ty) = checker.once("divisor", b, |checker, b| {
                let parts = [Op::FloorDivide, Op::Remainder].map(|op| {
                    let (kind, ty) = checker.calculated(op, a.clone(), b.clone(), span);
                    let value = Expr { kind, ty, span };
                    match width {
                        Some(size) => at_width(value, size),
                        None => checker.worked(value, &inputs),
                    }
                });

                let ty = Type::Tuple(parts.iter().map(|one| one.ty.clone()).collect());
                Expr { kind: ExprKind::Tuple(parts.into()), ty, span }
            });
            Expr { kind, ty, span }
        })
    }
}
