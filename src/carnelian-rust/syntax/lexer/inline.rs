//! Rust below a line `rust:`.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::lexer::verbatim::Texts;
use crate::syntax::token::Kind;

impl Lexer<'_> {
    /// Whether the line that begins here says only `rust:`.
    pub fn is_rust(&self) -> bool {
        let line = self.rest().lines().next().unwrap_or("");
        let behind = line.strip_prefix("rust").map(str::trim_start);
        let behind = behind.and_then(|behind| behind.strip_prefix(':')).map(str::trim_start);
        behind.is_some_and(|behind| behind.is_empty() || behind.starts_with('#'))
    }

    /// Takes the lines that are deeper than `deep` as they are, up to the first that is not.
    pub fn rust(&mut self, deep: usize) {
        let start = self.at;
        let (mut at, mut end) = (start, start);
        let mut texts = Texts::new();

        for line in self.rest().split_inclusive('\n') {
            let is_blank = line.trim().is_empty();
            let depth = line.len() - line.trim_start().len();
            if !is_blank && !texts.is_open() && depth <= deep {
                break;
            }
            texts.pass(line);

            at += line.len();
            if !is_blank {
                end = at;
            }
        }

        if texts.is_open() {
            self.wrong(start, "a text in this Rust does not end");
        }

        // The empty lines at the end say nothing.
        self.at = end;
        if end > start {
            let text = self.text[start..end].to_owned();
            self.push(Kind::Rust(text), start);
            self.push(Kind::Newline, end);
        }
    }
}
