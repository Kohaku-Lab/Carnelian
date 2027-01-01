//! Texts with values in them.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::FormatPart;

impl Parser {
    /// Reads the parts of one formatted text or template.
    pub fn format_parts(&mut self) -> Parsed<Vec<FormatPart>> {
        let template = self.here().kind == Kind::TemplateBegin;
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
                    let mut sizes = Vec::new();
                    while self.eat(&Kind::FormatOpen) {
                        sizes.push(self.value()?);
                        let close = Kind::FormatClose { debug: None, conversion: None, spec: None };
                        if !self.eat(&close) {
                            return self.fail_here("write just an integer inside this field");
                        }
                    }

                    let Kind::FormatClose { debug, conversion, spec } = self.here().kind.clone()
                    else {
                        let said = self.here().kind.say();
                        return self
                            .fail_here(format!("the value should end here; here is {said}"));
                    };

                    if template && (debug.is_some() || conversion.is_some() || spec.is_some()) {
                        return self.fail_here(
                            "a template passes values as they are; write just `{value}`",
                        );
                    }
                    self.step();
                    parts.push(FormatPart::Value { value, debug, conversion, spec, sizes });
                }

                _ => break,
            }
        }

        self.eat(&Kind::FormatEnd);
        Ok(parts)
    }
}
