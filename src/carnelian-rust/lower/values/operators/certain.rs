//! Operators for ints whose result always fits.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign};
use crate::lower::values::sized;
use crate::program::{self, ExprKind, Op};

impl Lowerer<'_> {
    /// Whether a value is the result of an operator that may stop the program.
    pub(super) fn is_step(&self, value: &program::Expr) -> bool {
        match value.kind {
            ExprKind::Arithmetic { .. } => !self.is_certain(value),
            ExprKind::Negate(_) => true,
            _ => false,
        }
    }

    /// Whether the result of an operator always fits, and Rust knows that it is an `i64`.
    fn is_certain(&self, value: &program::Expr) -> bool {
        let ExprKind::Arithmetic { op, left, right } = &value.kind else {
            return false;
        };
        let ints = &self.plan.ints;
        let is_number = |one: &program::Expr| matches!(one.kind, ExprKind::Int(_));

        match (op, &right.kind) {
            (Op::Both | Op::Either | Op::Differ, _) => {
                [left, right].iter().any(|one| is_number(one) || ints.is_typed(one))
            }
            (Op::Right, ExprKind::Int(0..=63)) => ints.is_typed(left),
            (Op::FloorDivide | Op::Remainder, ExprKind::Int(1..)) => true,
            _ => false,
        }
    }

    /// Such a result, by the operator of Rust itself.
    pub(super) fn certain(&mut self, value: &program::Expr) -> Option<Expr> {
        let ExprKind::Arithmetic { op, left, right } = &value.kind else {
            return None;
        };
        if !self.is_certain(value) {
            return None;
        }

        let is_typed = self.plan.ints.is_typed(left) || self.plan.ints.is_typed(right);
        let is_settled = self.plan.ints.is_settled(left);
        let (left, right) = (self.plain(left), self.plain(right));

        // Python rounds down, and so does this for a number above 0.
        let method = match op {
            Op::FloorDivide => "div_euclid",
            Op::Remainder => "rem_euclid",
            _ if is_typed => return Some(Expr::binary(left, Sign::Op(*op), right)),
            _ => return Some(Expr::binary(sized(left), Sign::Op(*op), sized(right))),
        };
        Some(match is_settled {
            true => left.method(method, vec![right]),
            false => Expr::Call { function: format!("i64::{method}"), args: vec![left, right] },
        })
    }
}
