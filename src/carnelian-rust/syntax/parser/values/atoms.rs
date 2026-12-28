//! Values without operators.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::{Expr, ExprKind};

impl Parser {
    /// Reads a value without operators: a number, a name or something in brackets.
    pub fn atom(&mut self) -> Parsed<Expr> {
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
