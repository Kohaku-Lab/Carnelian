//! Texts with values in them.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::FormatPart;

impl Parser {
    /// Reads the parts of one `f"..."`.
    pub fn format_parts(&mut self) -> Parsed<Vec<FormatPart>> {
        self.step();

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
        Ok(parts)
    }
}
