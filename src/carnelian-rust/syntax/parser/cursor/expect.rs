//! What has to be there, and failing when it is not.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::place::{Failed, Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::Name;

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

    /// Reads the name behind a `.`, where a word such as `take` means nothing else.
    pub fn attribute(&mut self) -> Parsed<Name> {
        let Token { kind, span } = self.here().clone();
        match kind {
            Kind::Word(text) => {
                self.step();
                Ok(Name { text, span })
            }
            _ => self.name("the attribute"),
        }
    }

    /// Reads the end of the line.
    pub fn end_line(&mut self) -> Parsed<()> {
        if self.eat(&Kind::Newline) {
            return Ok(());
        }

        if self.is_mark(";") {
            let message = "write one statement per line without `;`";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("put each statement on its own line", "a = 1"));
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
