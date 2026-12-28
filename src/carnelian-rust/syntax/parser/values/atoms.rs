//! Values without operators.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::{Expr, ExprKind};

impl Parser {
    /// Reads a number, a text, a name or something in brackets.
    pub fn atom(&mut self) -> Parsed<Expr> {
        let Token { kind, span } = self.here().clone();

        let kind = match kind {
            Kind::Int(digits) => ExprKind::Int(digits),
            Kind::Float(digits) => ExprKind::Float(digits),
            Kind::Text(text) => ExprKind::Text(text),

            Kind::Word(text) if text == "True" => ExprKind::Bool(true),
            Kind::Word(text) if text == "False" => ExprKind::Bool(false),
            Kind::Word(text) if text == "None" => ExprKind::None,
            Kind::Word(text) if !is_keyword(&text) => ExprKind::Name(text),

            Kind::Mark("(") => return self.bracketed(),
            Kind::Mark("[") => return self.list_value(),
            Kind::Mark("{") => return self.dict_value(),
            Kind::FormatBegin => return self.formatted(),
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
