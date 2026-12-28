//! The place of the parser in the tokens, and the small steps everything else is made of.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::Name;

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

// Reading what has to be there.
impl Parser {
    /// Reads `mark`, or says that it is missing at `place`.
    pub fn need(&mut self, mark: &str, place: &str) -> Parsed<()> {
        if self.eat_mark(mark) {
            return Ok(());
        }

        let message = format!("`{mark}` is missing {place}");
        self.fail(Diagnostic::new(Wrong::Syntax, self.behind(), message))
    }

    /// Reads a name for `what`, such as "the function".
    pub fn name(&mut self, what: &str) -> Parsed<Name> {
        let Token { kind, span } = self.here().clone();

        match kind {
            Kind::Word(text) if !is_keyword(&text) => {
                self.step();
                Ok(Name { text, span })
            }
            Kind::Word(text) => {
                self.fail_here(format!("`{text}` is a word of the language and cannot name {what}"))
            }
            other => {
                self.fail_here(format!("a name for {what} is missing; here is {}", other.say()))
            }
        }
    }

    /// Reads the end of the line.
    pub fn end_line(&mut self) -> Parsed<()> {
        if self.eat(&Kind::Newline) {
            return Ok(());
        }

        let said = self.here().kind.say();
        self.fail_here(format!("the line should end here, and goes on with {said}"))
    }

    /// Reads things with commas between them, up to a closing `mark` that is left to read.
    pub fn list<T>(
        &mut self,
        mark: &str,
        mut one: impl FnMut(&mut Self) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        let mut all = Vec::new();

        while !self.is_mark(mark) {
            all.push(one(self)?);
            if !self.eat_mark(",") {
                break;
            }
        }

        Ok(all)
    }
}

// Failing.
impl Parser {
    /// Notes a mistake and fails.
    pub fn fail<T>(&mut self, wrong: Diagnostic) -> Parsed<T> {
        self.found.push(wrong);
        Err(Failed)
    }

    /// Fails because of the token that comes next.
    pub fn fail_here<T>(&mut self, message: impl Into<String>) -> Parsed<T> {
        let span = self.here().span;
        self.fail(Diagnostic::new(Wrong::Syntax, span, message))
    }
}
