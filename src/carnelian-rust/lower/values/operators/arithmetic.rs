//! Arithmetic.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, Op};
use crate::source::Span;
use crate::types::{Size, Type};

impl Lowerer<'_> {
    /// The result of an operator. An int that does not fit stops at the line it is on.
    pub fn arithmetic(&mut self, value: &program::Expr) -> Expr {
        if value.ty != Type::Int {
            return self.of_floats(value);
        }
        if let Some(made) = self.certain(value) {
            return made;
        }

        let line = self.line(value.span);
        let method = if self.stands_alone { "value" } else { "at" };
        self.calculation(value).method(method, vec![line])
    }

    /// An int while it is being calculated.
    fn calculation(&mut self, value: &program::Expr) -> Expr {
        if self.is_step(value) {
            return self.step(value, |lowerer, inner| lowerer.calculation(inner));
        }

        let begin = self.plain(value);
        self.help(Helper::Int, vec![begin])
    }

    /// One operator. `first` lowers the value it begins with.
    fn step(
        &mut self,
        value: &program::Expr,
        first: impl Fn(&mut Self, &program::Expr) -> Expr,
    ) -> Expr {
        match &value.kind {
            ExprKind::Arithmetic { op: Op::Power, left, right } => {
                self.needs(Helper::IntPower);
                let base = first(self, left);
                base.method("pow", vec![self.plain(right)])
            }

            ExprKind::Arithmetic { op, left, right } => {
                if value.ty == Type::Int && matches!(op, Op::FloorDivide | Op::Remainder) {
                    self.needs(Helper::IntDivide);
                }
                let is_of_bits =
                    matches!(op, Op::Either | Op::Both | Op::Differ | Op::Left | Op::Right);
                if is_of_bits {
                    self.needs(Helper::IntBits);
                }

                let left = first(self, left);
                let right = match value.ty == Type::Int && self.is_step(right) {
                    true => self.calculation(right),
                    false => self.plain(right),
                };
                Expr::binary(left, Sign::Op(*op), right)
            }

            ExprKind::Negate(inner) => Expr::Negate(Box::new(first(self, inner))),
            _ => unreachable!("only operators come here"),
        }
    }

    /// An operator that gives a float. Those that Python does in its own way are helpers.
    fn of_floats(&mut self, value: &program::Expr) -> Expr {
        let ExprKind::Arithmetic { op, left, right } = &value.kind else {
            return self.step(value, |lowerer, inner| lowerer.plain(inner));
        };

        let helper = match op {
            Op::Add | Op::Subtract | Op::Multiply => {
                return self.step(value, |lowerer, inner| lowerer.plain(inner));
            }
            Op::Divide if left.ty == Type::Int => Helper::DivideInts,
            Op::Divide => Helper::Divide,
            Op::FloorDivide => Helper::FloorDivide,
            Op::Remainder => Helper::Remainder,
            Op::Power => Helper::Power,
            _ => unreachable!("only ints and sets have bits"),
        };

        let args = vec![self.plain(left), self.plain(right), self.line(value.span)];
        self.help(helper, args)
    }

    /// Wraps a scalar using the tuple struct constructor.
    pub fn distinct(&mut self, inner: &program::Expr, ty: &Type) -> (Expr, Rep) {
        let made = Expr::call(&owned(ty), self.owned(inner));
        (made, if ty.is_plain() { Rep::Plain } else { Rep::New })
    }

    /// A number that has only so much room, as an int or a float.
    pub fn widened(&mut self, value: &program::Expr, span: Span) -> Expr {
        let size = match value.ty {
            Type::Sized(size) => size,
            _ => return self.plain(value),
        };

        let made = self.plain(value);
        match size {
            Size::F32 => Expr::call("f64::from", made),
            Size::U64 | Size::Usize => {
                let line = self.line(span);
                self.help(Helper::Count, vec![made, line])
            }
            _ => Expr::call("i64::from", made),
        }
    }

    /// An int or a float as one of type `ty`, which has only so much room.
    pub fn narrowed(&mut self, value: &program::Expr, ty: &Type, span: Span) -> Expr {
        let Type::Sized(size) = ty else {
            return self.plain(value);
        };

        match (&value.kind, size) {
            (ExprKind::Widened(inner), _) if inner.ty == *ty => self.plain(inner),
            (ExprKind::Int(number), Size::F32) => Expr::Float(shortest(*number as f64)),
            (ExprKind::Float(number), Size::F32) => Expr::Float(shortest(*number)),
            (ExprKind::Int(_) | ExprKind::Float(_), _) => self.plain(value),
            (_, Size::F32) => self.plain(value).cast("f32"),
            _ => {
                self.needs(Helper::Fit);
                let args = vec![self.plain(value), self.line(span)];
                Expr::HelpAs { helper: Helper::Fit, ty: size.name().to_owned(), args }
            }
        }
    }

    /// An int as a float.
    pub fn float_of(&mut self, int: &program::Expr) -> Expr {
        if int.ty == Type::BigInt {
            let arg = self.read(int);
            return self.checked_big("float", vec![arg], int.span);
        }
        if let ExprKind::Int(number) = int.kind {
            return Expr::Float(number as f64);
        }

        Expr::Cast { value: Box::new(self.plain(int)), ty: "f64" }
    }
}

/// The float with the fewest digits that is the same number as an `f32`.
fn shortest(number: f64) -> f64 {
    (number as f32).to_string().parse().unwrap_or(number)
}
