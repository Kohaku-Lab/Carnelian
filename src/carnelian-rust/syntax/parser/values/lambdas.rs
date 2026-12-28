//! Small functions without a name.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Expr, ExprKind, Lambda};

impl Parser {
    /// Reads `lambda params: value`.
    pub fn lambda(&mut self) -> Parsed<Expr> {
        let start = self.step();

        let params = self.list(":", |parser| parser.name("the parameter"))?;
        self.need(":", "after the parameters of `lambda`")?;
        let value = self.value()?;

        let span = start.to(value.span);
        Ok(Expr { kind: ExprKind::Lambda(Box::new(Lambda { params, value })), span })
    }
}
