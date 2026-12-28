//! Rust, as far as the compiler writes it.

use std::collections::BTreeSet;

use crate::source::Span;

/// A Rust file.
#[derive(Clone, Debug)]
pub struct Module {
    pub functions: Vec<Function>,
    /// The helpers the functions call.
    pub helpers: BTreeSet<Helper>,
}

/// A function the compiler adds to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    /// Gives a number, or stops when it did not fit.
    Fits,
}

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug)]
pub struct Function {
    pub public: bool,
    pub name: String,
    pub params: Vec<Param>,
    pub gives: Option<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: String,
}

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

/// A value.
#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Name(String),
    /// `function(args)`
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// `on.name(args)`
    Method {
        on: Box<Expr>,
        name: &'static str,
        args: Vec<Expr>,
    },
    /// A call of a helper.
    Help {
        helper: Helper,
        args: Vec<Expr>,
    },
}
