//! The lines of a function.

use crate::source::Span;
use crate::syntax::tree::{Expr, Name, Op, Pattern, TypeName};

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
    Break,
    Continue,
    Return(Option<Expr>),
    /// `raise error`
    Raise(Expr),
    /// `name: ty = value`
    Assign {
        name: Name,
        ty: Option<TypeName>,
        value: Expr,
    },
    /// `place = value`, where the place is a part of something
    Put {
        place: Expr,
        value: Expr,
    },
    /// `place op= value`
    Update {
        place: Expr,
        op: Op,
        value: Expr,
    },
    /// `del place`
    Delete(Expr),
    /// `if` with every `elif`, and the lines of `else`
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        otherwise: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    /// `for target in source:`
    For {
        target: Pattern,
        source: Expr,
        body: Vec<Stmt>,
    },
    /// A value nobody takes, such as a call.
    Value(Expr),
    /// `rust:` with the lines below it. It is all that a function does.
    Rust(Vec<RustLine>),
}

/// A line of Rust in a program, without the space that all of them have.
#[derive(Clone, Debug)]
pub struct RustLine {
    pub text: String,
    /// Whether it begins inside of a text of Rust. Then it has all of its space.
    pub in_text: bool,
    pub span: Span,
}
