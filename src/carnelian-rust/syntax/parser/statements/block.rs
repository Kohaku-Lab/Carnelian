//! Blocks: the deeper lines below a line.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::Stmt;

impl Parser {
    /// Reads the block of a function.
    pub fn block(&mut self, what: &str) -> Parsed<Vec<Stmt>> {
        self.block_of(what, Self::statement)
    }

    /// Reads the `:` at the end of a line and the deeper lines below it, which belong to `what`.
    /// `one` reads a line.
    pub fn block_of<T>(
        &mut self,
        what: &str,
        one: impl FnMut(&mut Self) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        self.need(":", "at the end of the line")?;
        let colon = self.behind();
        self.end_line()?;

        if !self.eat(&Kind::Indent) {
            let message = format!("{what} has no lines below it");
            let wrong = Diagnostic::new(Wrong::Syntax, colon, message);
            return self.fail(wrong.or("indent what belongs to it, or do nothing", "    pass"));
        }

        Ok(self.lines(one))
    }

    /// Reads lines up to the end of the block, without those that are wrong.
    fn lines<T>(&mut self, mut one: impl FnMut(&mut Self) -> Parsed<T>) -> Vec<T> {
        let mut lines = Vec::new();

        while !self.eat(&Kind::Dedent) && self.here().kind != Kind::End {
            let start = self.at;
            let line = match self.here().kind {
                Kind::Indent => self.fail_here("this line is deeper than the one above it"),
                _ => one(self),
            };

            match line {
                Ok(line) => lines.push(line),
                Err(_) => self.recover(start),
            }
        }

        lines
    }
}
