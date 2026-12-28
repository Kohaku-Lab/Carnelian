//! The lines of a function.

use crate::program::Expr;
use crate::source::Span;

/// A line, and where it stands.
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// What a line does.
#[derive(Clone, Debug)]
pub enum StmtKind {
    Pass,
    Return(Option<Expr>),
    /// A name gets a value, for the first time or again.
    Assign {
        name: String,
        value: Expr,
    },
    /// A value nobody takes, such as a call.
    Value(Expr),
}

impl Stmt {
    /// The value in it.
    pub fn value(&self) -> Option<&Expr> {
        match &self.kind {
            StmtKind::Pass => None,
            StmtKind::Return(value) => value.as_ref(),
            StmtKind::Assign { value, .. } | StmtKind::Value(value) => Some(value),
        }
    }

    /// Whether the line after this one is never reached.
    pub fn ends_block(&self) -> bool {
        matches!(self.kind, StmtKind::Return(_))
    }
}
