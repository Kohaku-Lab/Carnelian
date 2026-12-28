//! What stands right behind a value.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Expr, ExprKind};

impl Parser {
    /// Reads a value and the calls behind it.
    pub fn called(&mut self) -> Parsed<Expr> {
        let mut value = self.atom()?;

        while self.eat_mark("(") {
            let args = self.list(")", Self::value)?;
            self.need(")", "after the arguments")?;

            let span = value.span.to(self.behind());
            value = Expr { kind: ExprKind::Call { callee: Box::new(value), args }, span };
        }

        Ok(value)
    }
}
