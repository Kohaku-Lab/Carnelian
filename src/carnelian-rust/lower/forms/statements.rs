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
    /// `break;`
    Break,
    /// `continue;`
    Continue,
    /// `value`, as the value of the block.
    Last(Expr),
    /// `value;`
    Value(Expr),
    /// `let _ = value;`
    Unused(Expr),
    /// `let mut name: ty = value;`, or without a value that comes later
    Let { mutable: bool, name: String, ty: Option<String>, value: Option<Expr> },
    /// `let Some(name) = value else { otherwise };`
    LetSome { name: String, value: Expr, otherwise: Vec<Stmt> },
    /// `place = value;`
    Assign { place: Expr, value: Expr },
    /// `for pattern in source { body }`
    For { pattern: String, source: Expr, body: Vec<Stmt> },
    /// `while condition { body }`, or `loop { body }`
    While { condition: Option<Expr>, body: Vec<Stmt> },
    /// A line that the user wrote in Rust.
    Rust(String),
    /// Such a line that begins inside of a text, with all of its space.
    RustInText(String),
    /// `if condition { body } else { otherwise }`
    If { condition: Expr, body: Vec<Stmt>, otherwise: Vec<Stmt> },
}
