//! Comparing how long things are, which needs no ints.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign};
use crate::program::{self, Comparison, ExprKind};
use crate::types::builtins::Function;

impl Lowerer<'_> {
    /// `len(a) op 2` or `len(a) op len(b)`, and whether something is empty.
    pub(super) fn compared_length(
        &mut self,
        op: Comparison,
        left: &program::Expr,
        right: &program::Expr,
    ) -> Option<Expr> {
        let of = measured(left)?;
        let Some(number) = written(right) else {
            measured(right)?;
            let (left, right) = (self.length(left)?, self.length(right)?);
            return Some(Expr::binary(left, Sign::Comparison(op), right));
        };

        // Nothing is shorter than something empty.
        let is_empty = match (op, number) {
            (Comparison::Equal | Comparison::LessOrEqual, 0) | (Comparison::Less, 1) => true,
            (Comparison::Differs | Comparison::Greater, 0) | (Comparison::GreaterOrEqual, 1) => {
                false
            }
            _ => {
                let length = self.length(left)?;
                return Some(Expr::binary(length, Sign::Comparison(op), Expr::Int(number)));
            }
        };
        let made = self.looked_through(of).method("is_empty", vec![]);
        Some(if is_empty { made } else { made.turned() })
    }

    /// `len(of)` as Rust has it.
    fn length(&mut self, value: &program::Expr) -> Option<Expr> {
        match self.plain(value) {
            Expr::Cast { value, .. } => Some(*value),
            _ => None,
        }
    }
}

/// What a value measures, if it is `len(...)`.
fn measured(value: &program::Expr) -> Option<&program::Expr> {
    match &value.kind {
        ExprKind::Builtin { function: Function::Len, args } => args.first(),
        _ => None,
    }
}

/// A number that is written out and no length is below it.
fn written(value: &program::Expr) -> Option<i64> {
    match value.kind {
        ExprKind::Int(number @ 0..) => Some(number),
        _ => None,
    }
}
