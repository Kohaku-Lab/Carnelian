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
            Some('f') if self.rest()[1..].starts_with(['"', '\'']) => self.formatted(),
            Some(one) if one.is_alphabetic() || one == '_' => self.word(),
            Some(one) if one.is_ascii_digit() => self.number(),
            Some(one) if one == '"' || one == '\'' => self.quoted(one),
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

    /// Reads a number.
    fn number(&mut self) {
        let start = self.at;
        self.digits();

        let point = self.rest().strip_prefix('.').is_some_and(begins_with_digit);
        if point {
            self.at += 1;
            self.digits();
        }
        let exponent = self.exponent();

        let written = self.text[start..self.at].replace('_', "");
        let kind = if point || exponent { Kind::Float(written) } else { Kind::Int(written) };
        self.push(kind, start);
    }

    /// Steps over digits and the underscores between them.
    fn digits(&mut self) {
        self.take_while(|one| one.is_ascii_digit() || one == '_');
    }

    /// Steps over an exponent such as `e-3`, if one stands here.
    fn exponent(&mut self) -> bool {
        let Some(after) = self.rest().strip_prefix(['e', 'E']) else {
            return false;
        };

        let digits = after.strip_prefix(['+', '-']).unwrap_or(after);
        if !begins_with_digit(digits) {
            return false;
        }

        self.at = self.text.len() - digits.len();
        self.digits();
        true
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

/// Whether a text begins with a digit.
fn begins_with_digit(text: &str) -> bool {
    text.starts_with(|one: char| one.is_ascii_digit())
}
