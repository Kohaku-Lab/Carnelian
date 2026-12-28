//! What Python may use of a file.

use crate::lower::forms::Expr;
use crate::source::Span;
use crate::types::Type;

/// The classes, errors and functions that Python sees.
#[derive(Clone, Debug)]
pub struct Binding {
    pub classes: Vec<PyClass>,
    pub errors: Vec<PyClass>,
    pub functions: Vec<PyFunction>,
    /// Whether a text can be no number, which is an error of its own.
    pub reads_numbers: bool,
}

/// A class with what Python sees of it.
#[derive(Clone, Debug)]
pub struct PyClass {
    /// Its name in Rust, which is that in Python too.
    pub name: String,
    pub fields: Vec<PyParam>,
    pub methods: Vec<PyFunction>,
    pub span: Span,
}

/// A function or a method.
#[derive(Clone, Debug)]
pub struct PyFunction {
    /// Its name in Python.
    pub name: String,
    pub rust: String,
    /// Whether a method changes its object.
    pub changes: bool,
    pub params: Vec<PyParam>,
    pub gives: Type,
    /// The Rust type of what it gives.
    pub gives_rust: String,
    pub owns: Owns,
    /// The Rust names of the errors it raises.
    pub raises: Vec<String>,
    /// The type for them when there are several.
    pub raises_as: Option<String>,
    pub span: Span,
}

/// What a function takes, or a class holds.
#[derive(Clone, Debug)]
pub struct PyParam {
    /// Its name in Rust.
    pub name: String,
    pub ty: Type,
    /// The Rust type of a value that somebody owns.
    pub rust: String,
    pub way: Way,
    pub default: Option<PyDefault>,
    /// Whether it is a field that others may use.
    pub is_public: bool,
}

/// The value when Python gives none.
#[derive(Clone, Debug)]
pub struct PyDefault {
    pub value: Expr,
    /// How the program writes it.
    pub written: String,
}

/// How an argument comes from Python to a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As a value of its own.
    Value,
    /// As a text that is only read.
    Text,
    /// As a value of its own that is only read.
    Look,
    /// As the object that Python has, to be read.
    Object,
    /// As the object that Python has, to be changed.
    ChangedObject,
    /// As a value of its own that goes back into the list of Python.
    ChangedList,
    /// As a value of its own that goes back into the dict of Python.
    ChangedDict,
}

/// How much of a result nobody else has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owns {
    Nothing,
    /// The list or dict, and not what is in it.
    Outside,
    All,
}

impl PyParam {
    /// Its name in Python.
    pub fn python(&self) -> &str {
        self.name.trim_start_matches("r#")
    }
}

impl Binding {
    /// Every function and method.
    pub fn all_functions(&self) -> impl Iterator<Item = &PyFunction> {
        let classes = self.classes.iter();
        classes.flat_map(|class| &class.methods).chain(&self.functions)
    }
}
