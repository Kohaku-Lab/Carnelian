//! What a program does with Rust crates.

use crate::imports::Shape;
use crate::program::{Expr, VarId};

/// A call of a function or a method of a crate.
#[derive(Clone, Debug)]
pub struct RustCall {
    /// The path of a function, or the name of a method.
    pub name: String,
    /// What a method is called on.
    pub of: Option<Expr>,
    pub args: Vec<Expr>,
    /// What Rust wants for each argument.
    pub takes: Vec<Shape>,
    pub gives: Shape,
    /// The variables that the result looks into.
    pub looks_into: Vec<VarId>,
}

impl RustCall {
    /// The values that it gets.
    pub fn values(&self) -> Vec<&Expr> {
        self.of.iter().chain(&self.args).collect()
    }
}
