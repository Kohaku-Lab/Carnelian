//! Arithmetic.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::program::{self, ExprKind, Op};
use crate::types::Type;

impl Lowerer<'_> {
    /// The result of an operator. An int that does not fit stops at the line it is on.
    pub fn arithmetic(&mut self, value: &program::Expr) -> Expr {
        if value.ty != Type::Int {
            return self.of_floats(value);
        }

        let line = self.line(value.span);
        let method = if self.stands_alone { "value" } else { "at" };
        self.calculation(value).method(method, vec![line])
    }

    /// An int while it is being calculated.
    fn calculation(&mut self, value: &program::Expr) -> Expr {
        if is_step(value) {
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
                let left = first(self, left);
                let right = match value.ty == Type::Int && is_step(right) {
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
        };
        let args = vec![self.plain(left), self.plain(right), self.line(value.span)];
        self.help(helper, args)
    }

    /// An int as a float.
    pub fn float_of(&mut self, int: &program::Expr) -> Expr {
        if let ExprKind::Int(number) = int.kind {
            return Expr::Float(number as f64);
        }

        Expr::Cast { value: Box::new(self.plain(int)), ty: "f64" }
    }
}

/// Whether a value is the result of an operator.
fn is_step(value: &program::Expr) -> bool {
    matches!(value.kind, ExprKind::Arithmetic { .. } | ExprKind::Negate(_))
}
