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
            Kind::Bytes(bytes) => ExprKind::Bytes(bytes),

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

    /// Reads a value in brackets, or a tuple; its place includes them.
    fn bracketed(&mut self) -> Parsed<Expr> {
        let start = self.step();
        if self.tokens.get(self.at + 1).is_some_and(|token| token.kind == Kind::Mark(":=")) {
            let name = self.name("the value of this condition")?;
            self.step();
            let value = Box::new(self.value()?);
            self.need(")", "after the value that gets the name")?;
            let kind = ExprKind::Bind { name, value };
            return Ok(Expr { kind, span: start.to(self.behind()) });
        }

        let mut all = self.list(")", Self::value)?;
        let is_open = self.tokens[self.at - 1].kind == Kind::Mark(",");
        self.need(")", "after the value in brackets")?;

        let span = start.to(self.behind());
        Ok(match (all.len(), is_open) {
            (1, false) => Expr { span, ..all.remove(0) },
            _ => Expr { kind: ExprKind::Tuple(all), span },
        })
    }

    /// Reads a value, or several with commas between them, which are a tuple.
    pub fn values(&mut self) -> Parsed<Expr> {
        let first = self.value()?;
        if !self.is_mark(",") {
            return Ok(first);
        }

        let start = first.span;
        let mut all = vec![first];
        while self.eat_mark(",") {
            let is_over = matches!(self.here().kind, Kind::Newline | Kind::Mark("=" | ":" | "]"));
            if is_over {
                break;
            }
            all.push(self.value()?);
        }
        Ok(Expr { kind: ExprKind::Tuple(all), span: start.to(self.behind()) })
    }
}
