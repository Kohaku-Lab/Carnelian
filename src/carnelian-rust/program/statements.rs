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
    /// A value nobody takes, such as a call.
    Value(Expr),
}

impl Stmt {
    /// Whether the line after this one is never reached.
    pub fn ends_block(&self) -> bool {
        matches!(self.kind, StmtKind::Return(_))
    }
}
