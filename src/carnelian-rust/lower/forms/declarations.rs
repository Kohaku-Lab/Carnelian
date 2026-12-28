//! A file, its types and its functions.

use std::collections::BTreeSet;

use crate::lower::forms::{Helper, Stmt};
use crate::source::Span;

/// A Rust file.
#[derive(Clone, Debug)]
pub struct Module {
    pub structs: Vec<Struct>,
    pub functions: Vec<Function>,
    /// The helpers the functions call.
    pub helpers: BTreeSet<Helper>,
}

/// `struct name { fields }`, with a function `new` that takes a value for each field.
#[derive(Clone, Debug)]
pub struct Struct {
    pub public: bool,
    pub name: String,
    pub fields: Vec<Field>,
    pub span: Span,
}

/// `name: ty` in a struct.
#[derive(Clone, Debug)]
pub struct Field {
    pub public: bool,
    pub name: String,
    pub ty: String,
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
