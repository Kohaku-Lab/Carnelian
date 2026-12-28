//! A file and its functions.

use std::collections::BTreeSet;

use crate::lower::forms::{Helper, Stmt};
use crate::source::Span;

/// A Rust file.
#[derive(Clone, Debug)]
pub struct Module {
    pub functions: Vec<Function>,
    /// The helpers the functions call.
    pub helpers: BTreeSet<Helper>,
}

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug)]
pub struct Function {
    pub public: bool,
    pub name: String,
    pub params: Vec<Param>,
    pub gives: Option<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: String,
}
