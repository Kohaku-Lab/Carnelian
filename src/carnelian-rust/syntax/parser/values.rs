//! Values and operators.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::{Expr, ExprKind, Op, NEGATE_BINDS};

impl Parser {
    /// Reads a value.
    pub fn value(&mut self) -> Parsed<Expr> {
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

    /// Reads a value and the calls behind it.
    fn called(&mut self) -> Parsed<Expr> {
        let mut value = self.atom()?;

        while self.eat_mark("(") {
            let args = self.list(")", Self::value)?;
            self.need(")", "after the arguments")?;

            let span = value.span.to(self.behind());
            value = Expr { kind: ExprKind::Call { callee: Box::new(value), args }, span };
        }

        Ok(value)
    }

    /// Reads a value without operators: a number, a name or something in brackets.
    fn atom(&mut self) -> Parsed<Expr> {
        let Token { kind, span } = self.here().clone();

        let kind = match kind {
            Kind::Int(digits) => ExprKind::Int(digits),
            Kind::Word(text) if !is_keyword(&text) => ExprKind::Name(text),
            Kind::Mark("(") => return self.bracketed(),
            other => {
                return self.fail_here(format!("a value is missing; here is {}", other.say()));
            }
        };

        self.step();
        Ok(Expr { kind, span })
    }

    /// Reads a value in brackets; its place includes them.
    fn bracketed(&mut self) -> Parsed<Expr> {
        let start = self.step();
        let inner = self.value()?;
        self.need(")", "after the value in brackets")?;

        Ok(Expr { span: start.to(self.behind()), ..inner })
    }
}
