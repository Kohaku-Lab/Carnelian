//! One line, and what it gives a value.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, Op, Stmt, StmtKind};

impl Parser {
    /// Reads one line of a function, with the block that belongs to it.
    pub fn statement(&mut self) -> Parsed<Stmt> {
        let start = self.here().span;
        if self.misplaced_rust() {
            return Ok(Stmt { kind: StmtKind::Pass, span: start });
        }

        if let Some(kind) = self.flow()? {
            return Ok(Stmt { kind, span: start.to(self.behind()) });
        }

        let kind = self.simple()?;
        let span = start.to(self.behind());
        self.end_line()?;
        Ok(Stmt { kind, span })
    }

    /// Reads what a line without a block does, up to its end.
    fn simple(&mut self) -> Parsed<StmtKind> {
        if self.eat_word("pass") {
            return Ok(StmtKind::Pass);
        }
        if self.eat_word("break") {
            return Ok(StmtKind::Break);
        }
        if self.eat_word("continue") {
            return Ok(StmtKind::Continue);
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
        if self.eat_word("del") {
            return Ok(StmtKind::Delete(self.value()?));
        }

        self.assignment()
    }

    /// Reads a value, or a place that gets one.
    fn assignment(&mut self) -> Parsed<StmtKind> {
        let target = self.value()?;

        if let Some(op) = Op::ALL.into_iter().find(|op| self.is_mark(op.update_mark())) {
            self.step();
            return Ok(StmtKind::Update { place: target, op, value: self.value()? });
        }
        if self.is_mark(",") {
            let message = "a line gives a value to one name";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("write a line for each", "first = ..."));
        }
        if !self.is_mark("=") && !self.is_mark(":") {
            return Ok(StmtKind::Value(target));
        }

        match target.kind {
            ExprKind::Name(text) => self.named(Name { text, span: target.span }),
            ExprKind::Attribute { .. } | ExprKind::Index { .. } => {
                self.need("=", "before the value")?;
                Ok(StmtKind::Put { place: target, value: self.value()? })
            }
            _ => {
                let message = "only a name, a field or an item can be given a value";
                self.fail(Diagnostic::new(Wrong::Syntax, target.span, message))
            }
        }
    }

    /// Reads the rest of `name: type = value`.
    fn named(&mut self, name: Name) -> Parsed<StmtKind> {
        let ty = match self.eat_mark(":") {
            true => Some(self.type_name()?),
            false => None,
        };

        self.need("=", "before the value")?;
        let value: Expr = self.value()?;
        Ok(StmtKind::Assign { name, ty, value })
    }
}
