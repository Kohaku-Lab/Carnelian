//! Any value.

use crate::source::Span;
use crate::syntax::tree::{Name, Op};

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
    /// A number with a point or an exponent, as it was written.
    Float(String),
    Text(String),
    Bool(bool),
    Name(String),
    Negate(Box<Expr>),
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    /// `of.name`
    Attribute {
        of: Box<Expr>,
        name: Name,
    },
    /// `of[at]`
    Index {
        of: Box<Expr>,
        at: Box<Expr>,
    },
    /// `of[from:to]`
    Slice {
        of: Box<Expr>,
        from: Option<Box<Expr>>,
        to: Option<Box<Expr>>,
    },
    List(Vec<Expr>),
    Comprehension(Box<Comprehension>),
    Lambda(Box<Lambda>),
}

/// A value in a call, which may say what it is for.
#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<Name>,
    pub value: Expr,
}

/// `[element for name in source if condition]`
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub element: Expr,
    pub name: Name,
    pub source: Expr,
    pub conditions: Vec<Expr>,
}

/// `lambda params: value`
#[derive(Clone, Debug)]
pub struct Lambda {
    pub params: Vec<Name>,
    pub value: Expr,
}
