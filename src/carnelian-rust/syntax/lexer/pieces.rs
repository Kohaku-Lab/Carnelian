//! The tokens within a line.

use crate::syntax::lexer::scan::{is_space, Lexer};
use crate::syntax::token::{Kind, MARKS};

impl Lexer<'_> {
    /// Reads the next piece of a line. False when the line is over.
    pub fn piece(&mut self) -> bool {
        // What stands between pieces.
        self.take_while(is_space);
        if self.next() == Some('#') {
            self.take_while(|one| one != '\n');
        }

        match self.next() {
            None | Some('\n') => return self.line_end(),
            Some(one) if one.is_alphabetic() || one == '_' => self.word(),
            Some(one) if one.is_ascii_digit() => self.number(),
            Some(one) => self.mark(one),
        }
        true
    }

    /// Ends the line, unless a bracket is still open. True when the line goes on.
    fn line_end(&mut self) -> bool {
        let goes_on = self.open > 0 && self.next().is_some() && !self.is_before_declaration();
        if !goes_on {
            self.open = 0;
            self.push(Kind::Newline, self.at);
        }

        self.skip_line_end();
        goes_on
    }

    /// Whether the line after this line end begins a declaration at the left edge.
    fn is_before_declaration(&self) -> bool {
        self.rest().starts_with(
            "
def ",
        )
    }

    /// Reads a name or a keyword.
    fn word(&mut self) {
        let start = self.at;
        let word = self.take_while(|one| one.is_alphanumeric() || one == '_');
        self.push(Kind::Word(word), start);
    }

    /// Reads a whole number.
    fn number(&mut self) {
        let start = self.at;
        let digits = self.take_while(|one| one.is_ascii_digit() || one == '_');
        self.push(Kind::Int(digits.replace('_', "")), start);
    }

    /// Reads an operator or a bracket, which begins with `first`.
    fn mark(&mut self, first: char) {
        let start = self.at;

        let Some(mark) = MARKS.iter().find(|mark| self.rest().starts_with(**mark)) else {
            self.at += first.len_utf8();
            return self.wrong(start, format!("`{first}` means nothing here"));
        };

        match *mark {
            "(" | "[" | "{" => self.open += 1,
            ")" | "]" | "}" => self.open = self.open.saturating_sub(1),
            _ => {}
        }

        self.at += mark.len();
        self.push(Kind::Mark(mark), start);
    }
}
