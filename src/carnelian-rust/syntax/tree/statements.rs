//! The lines of a function.

use crate::source::Span;
use crate::syntax::tree::{Expr, Name, TypeName};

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
    /// `raise error`
    Raise(Expr),
    /// `name: ty = value`
    Assign {
        name: Name,
        ty: Option<TypeName>,
        value: Expr,
    },
    /// A value nobody takes, such as a call.
    Value(Expr),
}
