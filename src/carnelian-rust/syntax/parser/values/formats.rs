//! Texts with values in them.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, FormatPart};

impl Parser {
    /// Reads `f"..."`.
    pub fn formatted(&mut self) -> Parsed<Expr> {
        let start = self.step();

        let mut parts = Vec::new();
        loop {
            match self.here().kind.clone() {
                Kind::Text(text) => {
                    self.step();
                    parts.push(FormatPart::Text(text));
                }

                Kind::FormatOpen => {
                    self.step();
                    let value = self.value()?;
                    let Kind::FormatClose { debug, repr, spec } = self.here().kind.clone() else {
                        let said = self.here().kind.say();
                        return self
                            .fail_here(format!("the value should end here; here is {said}"));
                    };
                    self.step();
                    parts.push(FormatPart::Value { value, debug, repr, spec });
                }

                _ => break,
            }
        }

        self.eat(&Kind::FormatEnd);
        Ok(Expr { kind: ExprKind::Format(parts), span: start.to(self.behind()) })
    }
}
