//! A file, its types and its functions.

use std::collections::BTreeSet;

use crate::lower::forms::{Binding, Helper, Stmt};
use crate::source::Span;

/// A Rust file.
#[derive(Clone, Debug)]
pub struct Module {
    /// Whether nobody keeps the `.crn` file, so that no message may name it.
    pub stands_alone: bool,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Helpers whose types the file shows to others.
    pub shows: Vec<&'static str>,
    pub structs: Vec<Struct>,
    pub error_sets: Vec<ErrorSet>,
    pub functions: Vec<Function>,
    /// The helpers the functions call.
    pub helpers: BTreeSet<Helper>,
    /// What Python may use, if it may use something.
    pub python: Option<Binding>,
}

/// `struct name { fields }`, with a function `new` that takes a value for each field.
#[derive(Clone, Debug)]
pub struct Struct {
    pub public: bool,
    pub name: String,
    /// Its name in the program.
    pub written: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub fields: Vec<Field>,
    /// Whether it is an error, which has a cause and can be shown.
    pub is_error: bool,
    /// Whether the program writes one as text.
    pub is_shown: bool,
    pub methods: Vec<Function>,
    pub span: Span,
}

/// `enum name`, one of several errors that a function gives.
#[derive(Clone, Debug)]
pub struct ErrorSet {
    pub public: bool,
    pub name: String,
    /// The name and the type of each.
    pub errors: Vec<(String, String)>,
    /// Smaller sets that turn into this one, with the names of their errors.
    pub from: Vec<(String, Vec<String>)>,
    pub span: Span,
}

/// `name: ty` in a struct.
#[derive(Clone, Debug)]
pub struct Field {
    pub public: bool,
    pub name: String,
    pub ty: String,
    pub span: Span,
}

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug)]
pub struct Function {
    pub public: bool,
    pub name: String,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// The `&self` or `&mut self` of a method.
    pub receiver: Option<&'static str>,
    pub params: Vec<Param>,
    pub gives: Option<String>,
    /// Whether what it gives is a `Result`.
    pub raises: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: String,
}
