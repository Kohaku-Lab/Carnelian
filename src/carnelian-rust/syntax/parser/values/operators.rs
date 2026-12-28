//! A value with its operators.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Expr, ExprKind, Op, NEGATE_BINDS};

impl Parser {
    /// Reads a value.
    pub fn value(&mut self) -> Parsed<Expr> {
        if self.is_word("lambda") {
            return self.lambda();
        }

        self.binary(0)
    }

    /// Reads a value and the operators behind it that bind at least as tightly as `least`.
    fn binary(&mut self, least: u8) -> Parsed<Expr> {
        let mut left = self.negated()?;

        while let Some(op) = self.operator().filter(|op| op.binds() >= least) {
            self.step();
            let right = self.binary(op.binds() + 1)?;

            let span = left.span.to(right.span);
            let kind = ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) };
            left = Expr { kind, span };
        }

        Ok(left)
    }

    /// The operator that comes next.
    fn operator(&self) -> Option<Op> {
        Op::ALL.into_iter().find(|op| self.is_mark(op.mark()))
    }

    /// Reads a value that may have a `-` before it.
    fn negated(&mut self) -> Parsed<Expr> {
        if !self.is_mark("-") {
            return self.called();
        }

        let start = self.step();
        let inner = self.binary(NEGATE_BINDS)?;

        let span = start.to(inner.span);
        Ok(Expr { kind: ExprKind::Negate(Box::new(inner)), span })
    }
}
