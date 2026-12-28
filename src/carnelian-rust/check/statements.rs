//! The lines of a function.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The lines of a block.
    pub fn block(&mut self, lines: &[tree::Stmt]) -> Vec<Stmt> {
        lines.iter().map(|line| Stmt { kind: self.statement(line), span: line.span }).collect()
    }

    /// One line.
    fn statement(&mut self, line: &tree::Stmt) -> StmtKind {
        match &line.kind {
            tree::StmtKind::Pass => StmtKind::Pass,
            tree::StmtKind::Value(value) => StmtKind::Value(self.value(value)),
            tree::StmtKind::Return(value) => {
                let value = value.as_ref().map(|value| self.value(value));
                self.returned(value.as_ref(), line.span);
                StmtKind::Return(value)
            }
        }
    }

    /// Checks that a `return` gives what the function promises.
    fn returned(&mut self, value: Option<&Expr>, line: Span) {
        let (given, span) = match value {
            Some(value) => (value.ty.clone(), value.span),
            None => (Type::None, line),
        };
        if self.gives.takes(&given) {
            return;
        }

        if self.gives == Type::None {
            let message = format!("this gives {given}, and the function gives nothing");
            self.wrong_type(span, message, "say so in its first line", format!("-> {given}:"));
        } else {
            let message = format!("the function gives {}, and this is {given}", self.gives);
            self.wrong(Kind::Type, span, message);
        }
    }
}
