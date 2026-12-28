//! What a module holds.

use crate::program::{Expr, Stmt, Variable};
use crate::source::Span;
use crate::types::Type;

/// A whole module.
#[derive(Clone, Debug)]
pub struct Program {
    pub classes: Vec<Class>,
    pub functions: Vec<Function>,
}

/// A class and its fields.
#[derive(Clone, Debug)]
pub struct Class {
    pub name: String,
    /// Whether it can be raised.
    pub is_error: bool,
    pub fields: Vec<Param>,
    /// Where its name stands.
    pub span: Span,
}

/// A function and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    /// Its variables; those of the parameters come first.
    pub vars: Vec<Variable>,
    pub gives: Type,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    pub body: Vec<Stmt>,
    /// Where its name stands.
    pub span: Span,
}

/// What a function takes, or a class holds, under a name.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    /// The value when none is given.
    pub default: Option<Expr>,
}

/// Whether other modules may use what has this name.
pub fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}
