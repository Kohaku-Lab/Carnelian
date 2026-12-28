//! Values with their types.

use crate::program::Op;
use crate::source::Span;
use crate::types::Type;

/// A value, what it is, and where it stands.
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}

/// Where a value comes from.
#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    /// A parameter.
    Local(String),
    Negate(Box<Expr>),
    Arithmetic {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A call of a function of this module.
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// Something that is wrong. A program with one is never lowered.
    Broken,
}
