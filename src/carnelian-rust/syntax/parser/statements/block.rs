//! Blocks: the deeper lines below a line.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::Stmt;

impl Parser {
    /// Reads the `:` at the end of a line and the deeper lines below it, which belong to `what`. One
    /// line may stand right behind the `:` instead.
    pub fn block(&mut self, what: &str) -> Parsed<Vec<Stmt>> {
        if let Some(body) = self.inline_body()? {
            return Ok(body);
        }

        self.begin_block(what)?;
        Ok(self.lines(Self::statement))
    }

    /// A single simple statement instead of an indented body.
    pub fn inline_body(&mut self) -> Parsed<Option<Vec<Stmt>>> {
        if !self.is_mark(":") || self.tokens[self.at + 1].kind == Kind::Newline {
            return Ok(None);
        }
        self.step();
        Ok(Some(vec![self.line()?]))
    }

    /// Reads the `:` at the end of a line, and goes to the first of the deeper lines below it.
    pub fn begin_block(&mut self, what: &str) -> Parsed<()> {
        self.need(":", "at the end of the line")?;
        let colon = self.behind();
        self.end_line()?;

        if !self.eat(&Kind::Indent) {
            let message = format!("{what} has no lines below it");
            let wrong = Diagnostic::new(Wrong::Syntax, colon, message);
            if what == "`match`" {
                self.recover_cases();
                return self.fail(wrong.or("indent its cases", "    case ...:"));
            }
            return self.fail(wrong.or("indent what belongs to it, or do nothing", "    pass"));
        }

        Ok(())
    }

    /// Reads lines up to the end of the block, without those that are wrong. `one` reads a line.
    pub fn lines<T>(&mut self, mut one: impl FnMut(&mut Self) -> Parsed<T>) -> Vec<T> {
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
