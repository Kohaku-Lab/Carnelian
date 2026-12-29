//! What a program does with Rust crates.

use crate::imports::Shape;
use crate::program::{Expr, VarId};
use crate::types::Type;

/// A call of a function or a method of a crate.
#[derive(Clone, Debug)]
pub struct RustCall {
    pub name: RustName,
    /// What a method is called on.
    pub of: Option<Expr>,
    pub args: Vec<Expr>,
    /// What Rust wants for each argument.
    pub takes: Vec<Shape>,
    pub gives: Shape,
    /// Whether it may give an error instead.
    pub raises: bool,
    /// The types that nothing but the program says. `None` is for one that Rust finds out.
    pub types: Vec<Option<Type>>,
    /// The variables that the result looks into.
    pub looks_into: Vec<VarId>,
}

/// How Rust names what is called.
#[derive(Clone, Debug)]
pub enum RustName {
    /// The path of a function.
    Path(String),
    /// A function of a type, which has these types in its brackets.
    OfType(String, Vec<Type>, String),
    /// A method of the value itself.
    Method(String),
    /// A method that the value has by the trait at this path.
    OfTrait(String, String),
}

impl RustCall {
    /// The values that it gets.
    pub fn values(&self) -> Vec<&Expr> {
        self.of.iter().chain(&self.args).collect()
    }
}
