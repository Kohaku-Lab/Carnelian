//! A value with its operators.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Op, Unary, UNARY_BINDS};

impl Parser {
    /// Reads what a comparison compares.
    pub fn sum(&mut self) -> Parsed<Expr> {
        self.binary(0)
    }

    /// Reads a value and the operators behind it that bind at least as tightly as `least`.
    fn binary(&mut self, least: u8) -> Parsed<Expr> {
        let mut left = self.factor()?;

        while let Some(op) = self.operator().filter(|op| op.binds() >= least) {
            self.step();
            let right = self.binary(op.binds() + 1)?;

            let span = left.span.to(right.span);
            let kind = ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) };
            left = Expr { kind, span };
        }

        if self.is_mark("@")
            && !self.tokens.get(self.at + 1).is_some_and(|one| one.kind == Kind::Mark("="))
        {
            let message = "`@` for matrix multiplication is not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("call a method instead", "a.matmul(b)"));
        }

        Ok(left)
    }

    /// The operator that comes next.
    fn operator(&self) -> Option<Op> {
        Op::ALL.into_iter().find(|op| *op != Op::Power && self.is_mark(op.mark()))
    }

    /// A signed or inverted value, including any power on its right.
    fn factor(&mut self) -> Parsed<Expr> {
        let Some(op) = Unary::ALL.into_iter().find(|op| self.is_mark(op.mark())) else {
            return self.power();
        };

        let start = self.step();
        let inner = self.binary(UNARY_BINDS)?;

        let span = start.to(inner.span);
        Ok(Expr { kind: ExprKind::Unary(op, Box::new(inner)), span })
    }

    /// Reads a value that may have a power behind it. `a ** b ** c` is `a ** (b ** c)`.
    fn power(&mut self) -> Parsed<Expr> {
        let start = self.here().span;
        let base = if self.eat_word("await") {
            let call = self.called()?;
            let span = start.to(call.span);
            Expr { kind: ExprKind::Await(Box::new(call)), span }
        } else {
            self.called()?
        };

        if !self.eat_mark(Op::Power.mark()) {
            return Ok(base);
        }

        let exponent = self.factor()?;
        let span = base.span.to(exponent.span);
        let (left, right) = (Box::new(base), Box::new(exponent));
        Ok(Expr { kind: ExprKind::Binary { op: Op::Power, left, right }, span })
    }
}
