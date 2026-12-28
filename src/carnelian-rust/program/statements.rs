//! The lines of a function.

use crate::program::{Each, Expr, ExprKind, VarId};
use crate::source::Span;
use crate::syntax::tree::RustLine;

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
    /// The error goes to the caller.
    Raise(Expr),
    /// A variable that gets its first value in every branch of the next line.
    Declare(VarId),
    /// A variable gets a value.
    Set {
        var: VarId,
        value: Expr,
        is_first: bool,
    },
    /// A part of something gets a value.
    Put {
        place: Expr,
        value: Expr,
    },
    /// An entry of a dict goes.
    Delete(Expr),
    If {
        condition: Expr,
        body: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        each: Box<Each>,
        body: Vec<Stmt>,
    },
    /// A value nobody takes, such as a call.
    Value(Expr),
    /// All that a function does, written in Rust.
    Rust(Vec<RustLine>),
}

impl Stmt {
    /// The values right in this line, without those in its blocks.
    pub fn values(&self) -> Vec<&Expr> {
        match &self.kind {
            StmtKind::Return(Some(value)) | StmtKind::Raise(value) => vec![value],
            StmtKind::Set { value, .. } | StmtKind::Value(value) => vec![value],
            StmtKind::Put { place, value } => vec![place, value],
            StmtKind::Delete(place) => vec![place],
            StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => vec![condition],
            StmtKind::For { each, .. } => each.values(),
            _ => vec![],
        }
    }

    /// The blocks below this line.
    pub fn blocks(&self) -> Vec<&[Stmt]> {
        match &self.kind {
            StmtKind::If { body, otherwise, .. } => vec![body, otherwise],
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => vec![body],
            _ => vec![],
        }
    }

    /// Whether the line after this one is never reached.
    pub fn ends_block(&self) -> bool {
        let ends = |lines: &[Stmt]| lines.iter().any(Stmt::ends_block);

        match &self.kind {
            StmtKind::Break | StmtKind::Continue => true,
            StmtKind::Return(_) | StmtKind::Raise(_) | StmtKind::Rust(_) => true,
            StmtKind::If { body, otherwise, .. } => ends(body) && ends(otherwise),
            StmtKind::While { condition, body } => {
                matches!(condition.kind, ExprKind::Bool(true)) && !body.iter().any(Stmt::breaks)
            }
            _ => false,
        }
    }

    /// Whether this line leaves the loop around it.
    fn breaks(&self) -> bool {
        match &self.kind {
            StmtKind::Break => true,
            StmtKind::If { body, otherwise, .. } => body.iter().chain(otherwise).any(Stmt::breaks),
            _ => false,
        }
    }
}
