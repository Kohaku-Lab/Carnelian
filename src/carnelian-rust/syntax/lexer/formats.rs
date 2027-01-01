//! The width and precision fields after the colon in a formatted text.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::token::Kind;

impl Lexer<'_> {
    /// Reads the expressions as tokens, leaving `{}` for each in the specification.
    pub(super) fn specification(&mut self, nested: bool) -> String {
        self.at += 1;
        let mut spec = String::new();
        loop {
            spec.push_str(&self.take_while(|c| !matches!(c, '{' | '}' | '\n')));
            if self.next() != Some('{') {
                return spec;
            }
            if nested {
                self.wrong(self.at, "a width or precision cannot itself contain a format");
                return spec;
            }

            let open = self.at;
            self.at += 1;
            self.push(Kind::FormatOpen, open);
            self.take_while(|c| matches!(c, ' ' | '\t'));
            if !self.value_part(open, true) {
                return spec;
            }
            spec.push_str("{}");
        }
    }
}
