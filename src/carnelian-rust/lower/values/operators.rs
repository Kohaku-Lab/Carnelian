//! Arithmetic.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// The result of an operator. An int that does not fit stops at the line it is on.
    pub fn arithmetic(&mut self, value: &program::Expr) -> Expr {
        if value.ty != Type::Int {
            return self.step(value, |lowerer, inner| lowerer.plain(inner));
        }

        let line = self.line(value.span);
        self.calculation(value).method("at", vec![line])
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
            ExprKind::Arithmetic { op, left, right } => {
                let left = Box::new(first(self, left));
                let right = Box::new(match value.ty == Type::Int && is_step(right) {
                    true => self.calculation(right),
                    false => self.plain(right),
                });
                Expr::Binary { sign: Sign::Op(*op), left, right }
            }

            ExprKind::Negate(inner) => Expr::Negate(Box::new(first(self, inner))),
            _ => unreachable!("only operators come here"),
        }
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
