//! Texts in quotes.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::token::Kind;

impl Lexer<'_> {
    /// Reads a text that begins with `quote` and ends with the same.
    pub fn quoted(&mut self, quote: char) {
        let start = self.at;
        let mut text = String::new();
        self.at += 1;

        loop {
            match self.next() {
                None | Some('\n') => {
                    return self
                        .wrong(start, format!("the text does not end; `{quote}` is missing"))
                }

                Some('\\') => text.extend(self.escaped()),
                Some(one) => {
                    self.at += one.len_utf8();
                    if one == quote {
                        break;
                    }
                    text.push(one);
                }
            }
        }

        self.push(Kind::Text(text), start);
    }

    /// Reads a `\\` and the character it changes.
    fn escaped(&mut self) -> Option<char> {
        let start = self.at;
        self.at += 1;
        let one = self.next().filter(|one| *one != '\n')?;
        self.at += one.len_utf8();

        let meant = match one {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            '\\' | '\'' | '"' => one,
            _ => {
                self.wrong(start, format!("`\\{one}` means nothing; a backslash is `\\\\`"));
                return None;
            }
        };
        Some(meant)
    }
}
