//! Arithmetic on integers of arbitrary size.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::program::{self, Op};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// An arbitrary-size integer literal.
    pub fn big_literal(digits: &str, base: u32) -> Expr {
        let args = vec![Expr::Text(digits.to_owned()), Expr::Int(i64::from(base))];
        Expr::Call { function: "carnelian_std::bigint::literal".to_owned(), args }
    }

    /// Compares a bigint and a float in the order they were given.
    pub fn compare_big(sign: Sign, a: Expr, b: Expr, reversed: bool) -> Expr {
        let method = if reversed { "compare_float" } else { "compare" };
        let function = format!("carnelian_std::bigint::{method}");
        let result = Expr::Call { function, args: vec![a, b] };
        Expr::binary(result, sign, Expr::Float(0.0))
    }

    /// A call that checks the result and names the line of the operation.
    pub fn checked_big(&mut self, name: &str, args: Vec<Expr>, span: Span) -> Expr {
        let result = Expr::Call { function: format!("carnelian_std::bigint::{name}"), args };
        let line = self.line(span);
        self.help(Helper::BigResult, vec![result, line])
    }

    /// `bigint(value)` or an integer used as a bigint.
    pub fn bigint(&mut self, value: &program::Expr, span: Span) -> Expr {
        match value.ty {
            Type::Str => {
                let text = self.read(value);
                self.help(Helper::ParseBigInt, vec![text])
            }
            Type::Float => {
                let arg = self.plain(value);
                self.checked_big("number", vec![arg], span)
            }

            Type::BigInt => self.owned(value),
            _ => {
                let n = self.plain(value);
                let arg = match value.ty {
                    Type::Bool => n.cast("i64"),
                    _ => crate::lower::values::sized(n),
                };
                Expr::call("carnelian_std::bigint::BigInt::from", arg)
            }
        }
    }

    /// A bigint operator with its operands evaluated once and in order.
    pub fn big_operation(
        &mut self,
        op: Op,
        left: &program::Expr,
        right: &program::Expr,
        span: Span,
    ) -> Expr {
        let left = self.read(left);
        let right = self.read(right);

        let function = match op {
            Op::Power => "power",
            Op::Left => "left",
            Op::Right => "right",
            Op::Divide => "divide",
            Op::FloorDivide => "floor",
            Op::Remainder => "remainder",
            _ => return Expr::binary(left, Sign::Op(op), right),
        };
        self.checked_big(function, vec![left, right], span)
    }
}
