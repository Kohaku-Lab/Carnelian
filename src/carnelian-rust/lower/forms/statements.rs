//! The lines of a function.

use crate::lower::forms::Expr;
use crate::source::Span;

/// A line, and the part of the `.crn` file it comes from.
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// What a line is.
#[derive(Clone, Debug)]
pub enum StmtKind {
    /// `return value;`
    Return(Option<Expr>),
    /// `value`, as the value of the block.
    Last(Expr),
    /// `value;`
    Value(Expr),
}
