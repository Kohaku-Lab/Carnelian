//! What stands at the left edge of a file.

use crate::source::Span;
use crate::syntax::tree::{Expr, Stmt};

/// A whole file.
#[derive(Clone, Debug)]
pub struct Module {
    pub items: Vec<Item>,
}

/// One declaration.
#[derive(Clone, Debug)]
pub enum Item {
    Class(Class),
    Function(Function),
}

impl Item {
    /// The name it declares.
    pub fn name(&self) -> &Name {
        match self {
            Item::Class(class) => &class.name,
            Item::Function(function) => &function.name,
        }
    }
}

/// A name, and where it was written.
#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// `class name(base):` and its fields.
#[derive(Clone, Debug)]
pub struct Class {
    pub name: Name,
    pub base: Option<Name>,
    pub fields: Vec<Param>,
}

/// `def name(params) -> gives raises errors:` and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: Name,
    pub params: Vec<Param>,
    /// The type after `->`; without one the function gives nothing.
    pub gives: Option<TypeName>,
    /// The errors after `raises`.
    pub raises: Vec<Name>,
    pub body: Vec<Stmt>,
}

/// `name: type = default`, a parameter or a field.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: Name,
    pub ty: TypeName,
    pub default: Option<Expr>,
}

/// A type as it was written, such as `list[int]`.
#[derive(Clone, Debug)]
pub struct TypeName {
    pub name: Name,
    /// The types in its brackets.
    pub args: Vec<TypeName>,
}
