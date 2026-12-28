//! Blocks and the lines in them.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Stmt, StmtKind};

impl Parser {
    /// Reads the `:` at the end of a line and the deeper lines below it, which belong to `what`.
    pub fn block(&mut self, what: &str) -> Parsed<Vec<Stmt>> {
        self.need(":", "at the end of the line")?;
        let colon = self.behind();
        self.end_line()?;

        if !self.eat(&Kind::Indent) {
            let message = format!("{what} has no lines below it");
            let wrong = Diagnostic::new(Wrong::Syntax, colon, message);
            return self.fail(wrong.or("indent what belongs to it, or do nothing", "    pass"));
        }

        Ok(self.lines())
    }

    /// Reads lines up to the end of the block, without those that are wrong.
    fn lines(&mut self) -> Vec<Stmt> {
        let mut lines = Vec::new();

        while !self.eat(&Kind::Dedent) && self.here().kind != Kind::End {
            let start = self.at;
            match self.statement() {
                Ok(line) => lines.push(line),
                Err(_) => self.recover(start),
            }
        }

        lines
    }

    /// Reads one line.
    fn statement(&mut self) -> Parsed<Stmt> {
        if self.here().kind == Kind::Indent {
            return self.fail_here("this line is deeper than the one above it");
        }

        let start = self.here().span;
        let kind = self.statement_kind()?;
        let span = start.to(self.behind());

        self.end_line()?;
        Ok(Stmt { kind, span })
    }

    /// Reads what a line does, up to its end.
    fn statement_kind(&mut self) -> Parsed<StmtKind> {
        if self.eat_word("pass") {
            return Ok(StmtKind::Pass);
        }

        if self.eat_word("return") {
            let value = match self.here().kind {
                Kind::Newline => None,
                _ => Some(self.value()?),
            };
            return Ok(StmtKind::Return(value));
        }

        Ok(StmtKind::Value(self.value()?))
    }
}
