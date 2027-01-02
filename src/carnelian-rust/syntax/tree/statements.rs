//! The lines of a function.

use crate::source::Span;
use crate::syntax::tree::{Arm, Expr, Function, Name, Op, Pattern, TypeName};

/// A line, and where it stands.
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

impl Stmt {
    /// The value that this line gives to what takes that of a `match`, as `taker` does. Another line leaves.
    pub fn given_to(&self, taker: &StmtKind) -> Option<&Expr> {
        if std::mem::discriminant(taker) != std::mem::discriminant(&self.kind) {
            return None;
        }

        match &self.kind {
            StmtKind::Return(given) => given.as_ref(),
            StmtKind::Assign { value, .. } | StmtKind::Put { value, .. } => Some(value),
            _ => None,
        }
    }
}

/// What a line does.
#[derive(Clone, Debug)]
pub enum StmtKind {
    Pass,
    Break,
    Continue,
    Return(Option<Expr>),
    Yield(Expr),
    /// `raise`, or `raise error` with an optional explicit cause.
    Raise {
        error: Option<Expr>,
        cause: Option<Expr>,
    },
    /// A local name whose value will be assigned later.
    Declare {
        name: Name,
        ty: TypeName,
    },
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
    /// `a, b = value`, where `target` is a tuple of places
    Unpack {
        target: Expr,
        rest: Option<usize>,
        value: Expr,
    },
    /// Several targets receiving the same value.
    Chain {
        targets: Vec<Pattern>,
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
    /// `match subject:`
    Match {
        subject: Expr,
        arms: Vec<Arm>,
        /// For one that gives a value, the line that takes it, with `None` in its place.
        taker: Option<Box<StmtKind>>,
    },
    /// `try:` with every `except`, and the lines of `else` and `finally`
    Try {
        body: Vec<Stmt>,
        handlers: Vec<Handler>,
        otherwise: Vec<Stmt>,
        finally: Vec<Stmt>,
    },
    /// Independent lines that start together.
    Together(Vec<Stmt>),
    /// `with value as name:`
    With {
        items: Vec<WithItem>,
        body: Vec<Stmt>,
    },
    /// `assert condition, message`
    Assert {
        condition: Expr,
        message: Option<Expr>,
    },
    /// `def name(...):`, a function that only these lines know
    Function(Box<Function>),
    /// A value nobody takes, such as a call.
    Value(Expr),
    /// `rust:` with the lines below it. It is all that a function does.
    Rust(Vec<RustLine>),
}

/// `except errors as name:`
#[derive(Clone, Debug)]
pub struct Handler {
    pub errors: Vec<Name>,
    pub name: Option<Name>,
    pub body: Vec<Stmt>,
}

/// `value as target` behind `with`.
#[derive(Clone, Debug)]
pub struct WithItem {
    pub value: Expr,
    pub target: Option<Pattern>,
}

/// A line of Rust in a program, without the space that all of them have.
#[derive(Clone, Debug)]
pub struct RustLine {
    pub text: String,
    /// Whether it begins inside of a text of Rust. Then it has all of its space.
    pub in_text: bool,
    pub span: Span,
}
