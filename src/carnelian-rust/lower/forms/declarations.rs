//! A file, its types and its functions.

use std::collections::BTreeSet;

use crate::lower::forms::{Binding, Expr, Helper, Stmt};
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
    pub consts: Vec<Const>,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    /// Types of other files that this one writes as text.
    pub shown_structs: Vec<Struct>,
    pub shown_enums: Vec<Enum>,
    pub error_sets: Vec<ErrorSet>,
    pub functions: Vec<Function>,
    /// The types of other files that turn into the `ParseError` of this one.
    pub parses: Vec<String>,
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

/// `const name: ty = value;`, or a `static` that is made when it is needed first.
#[derive(Clone, Debug)]
pub struct Const {
    pub public: bool,
    pub name: String,
    pub ty: String,
    pub value: Expr,
    /// Whether it has to be made while the program runs.
    pub is_made: bool,
    pub span: Span,
}

/// `enum name { variants }`.
#[derive(Clone, Debug)]
pub struct Enum {
    pub public: bool,
    pub name: String,
    /// Its name in the program.
    pub written: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The traits that Rust derives for it.
    pub can: Vec<&'static str>,
    pub variants: Vec<Variant>,
    /// Whether the program writes one as text.
    pub is_shown: bool,
    pub methods: Vec<Function>,
    pub span: Span,
}

/// `name { fields }` in an enum.
#[derive(Clone, Debug)]
pub struct Variant {
    pub name: String,
    /// Its name in the program.
    pub written: String,
    pub fields: Vec<Field>,
    pub span: Span,
}

/// `enum name`, one of several errors that a function gives.
#[derive(Clone, Debug)]
pub struct ErrorSet {
    pub public: bool,
    pub name: String,
    /// The name and the type of each.
    pub errors: Vec<(String, String)>,
    /// The types of other files that are its `ParseError`, too.
    pub parses: Vec<String>,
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
    /// Whether a value may be replaced before anybody looks at it, because something could fail between.
    pub is_replaced: bool,
    /// Whether `cargo test` runs it.
    pub is_test: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: String,
}
