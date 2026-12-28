//! Blocks and the lines in them.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, Stmt, StmtKind};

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

    /// Reads one line of a function.
    fn statement(&mut self) -> Parsed<Stmt> {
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

        if self.eat_word("raise") {
            return Ok(StmtKind::Raise(self.value()?));
        }

        let value = self.value()?;
        if self.is_mark("=") || self.is_mark(":") {
            return self.assign(value);
        }
        Ok(StmtKind::Value(value))
    }

    /// Reads the rest of `target: type = value`.
    fn assign(&mut self, target: Expr) -> Parsed<StmtKind> {
        let ExprKind::Name(text) = target.kind else {
            let message = "only a name can be given a value";
            return self.fail(Diagnostic::new(Wrong::Syntax, target.span, message));
        };

        let ty = match self.eat_mark(":") {
            true => Some(self.type_name()?),
            false => None,
        };
        self.need("=", "before the value")?;

        let name = Name { text, span: target.span };
        Ok(StmtKind::Assign { name, ty, value: self.value()? })
    }
}
