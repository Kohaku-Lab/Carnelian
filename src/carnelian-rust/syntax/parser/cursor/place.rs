//! The place of the parser in the tokens: looking, and moving on.

use crate::diagnostics::Diagnostic;
use crate::source::Span;
use crate::syntax::token::{Kind, Token};

/// The place of the parser in the tokens, and what it found wrong.
pub struct Parser {
    pub tokens: Vec<Token>,
    pub at: usize,
    pub found: Vec<Diagnostic>,
}

/// Something could not be read; the reason is among the diagnostics.
pub struct Failed;

/// What was read, unless it failed.
pub type Parsed<T> = Result<T, Failed>;

// Looking.
impl Parser {
    /// The token that comes next.
    pub fn here(&self) -> &Token {
        &self.tokens[self.at]
    }

    /// Whether `mark` comes next.
    pub fn is_mark(&self, mark: &str) -> bool {
        matches!(self.here().kind, Kind::Mark(one) if one == mark)
    }

    /// Whether `word` comes next.
    pub fn is_word(&self, word: &str) -> bool {
        matches!(&self.here().kind, Kind::Word(one) if one == word)
    }

    /// The place right behind the last token that was read.
    pub fn behind(&self) -> Span {
        let end = match self.at {
            0 => 0,
            _ => self.tokens[self.at - 1].span.end,
        };
        Span::new(end, end)
    }
}

// Moving on.
impl Parser {
    /// Steps over the next token and gives its place. `End` is never passed.
    pub fn step(&mut self) -> Span {
        let span = self.here().span;
        self.at = (self.at + 1).min(self.tokens.len() - 1);
        span
    }

    /// Steps over a token of `kind`, if one comes next.
    pub fn eat(&mut self, kind: &Kind) -> bool {
        let there = self.here().kind == *kind;
        if there {
            self.step();
        }
        there
    }

    /// Steps over `mark`, if it comes next.
    pub fn eat_mark(&mut self, mark: &str) -> bool {
        let there = self.is_mark(mark);
        if there {
            self.step();
        }
        there
    }

    /// Steps over `word`, if it comes next.
    pub fn eat_word(&mut self, word: &str) -> bool {
        let there = self.is_word(word);
        if there {
            self.step();
        }
        there
    }
}
