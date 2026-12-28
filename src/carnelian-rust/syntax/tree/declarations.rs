//! What stands at the left edge of a file.

use crate::source::Span;
use crate::syntax::tree::Stmt;

/// A whole file.
#[derive(Clone, Debug)]
pub struct Module {
    pub functions: Vec<Function>,
}

/// A name, and where it was written.
#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// `def name(params) -> gives:` and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: Name,
    pub params: Vec<Param>,
    /// The type after `->`; without one the function gives nothing.
    pub gives: Option<TypeName>,
    pub body: Vec<Stmt>,
}

/// `name: type` in the head of a function.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: Name,
    pub ty: TypeName,
}

/// A type as it was written.
#[derive(Clone, Debug)]
pub struct TypeName {
    pub name: Name,
}
