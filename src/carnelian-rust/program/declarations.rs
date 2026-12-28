//! What a module holds.

use crate::program::Stmt;
use crate::source::Span;
use crate::types::Type;

/// A whole module.
#[derive(Clone, Debug)]
pub struct Program {
    pub functions: Vec<Function>,
}

/// A function and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub gives: Type,
    pub body: Vec<Stmt>,
    /// Where its name stands.
    pub span: Span,
}

/// What a function takes under a name.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: Type,
}

impl Function {
    /// Whether other modules may use it.
    pub fn is_public(&self) -> bool {
        !self.name.starts_with('_')
    }
}
