//! Any value.

use crate::source::Span;
use crate::syntax::tree::Op;

/// A value, and where it stands.
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

/// How a value is written.
#[derive(Clone, Debug)]
pub enum ExprKind {
    /// The digits of a whole number.
    Int(String),
    Name(String),
    Negate(Box<Expr>),
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
}
