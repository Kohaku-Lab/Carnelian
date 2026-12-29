//! What a module holds.

use std::collections::BTreeMap;

use crate::program::{Expr, Mode, Stmt, Variable};
use crate::source::Span;
use crate::types::Type;

/// A whole module.
#[derive(Clone, Debug, Default)]
pub struct Program {
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The types of crates that have a name here, with the path of each.
    pub imports: BTreeMap<String, String>,
    /// The classes and enums of other files that are known here, without their methods. The name of each
    /// has the path to its file before it.
    pub others: Vec<Class>,
    pub other_enums: Vec<Enum>,
    /// The types for the errors of the functions of other files that raise several, by the names of these.
    pub sets: BTreeMap<String, String>,
    pub consts: Vec<Const>,
    pub classes: Vec<Class>,
    pub enums: Vec<Enum>,
    pub functions: Vec<Function>,
}

impl Program {
    /// Every function and method, each with the class it belongs to.
    pub fn all_functions(&self) -> impl Iterator<Item = (&Function, Option<&str>)> {
        let methods = self
            .classes
            .iter()
            .flat_map(|class| class.methods.iter().map(|one| (one, Some(class.name.as_str()))));
        let of_enums = self
            .enums
            .iter()
            .flat_map(|one| one.methods.iter().map(|method| (method, Some(one.name.as_str()))));
        self.functions.iter().map(|one| (one, None)).chain(methods).chain(of_enums)
    }
}

/// A value that has a name in the whole file.
#[derive(Clone, Debug)]
pub struct Const {
    pub name: String,
    pub value: Expr,
    /// Where its name stands.
    pub span: Span,
}

/// An enum with its variants and methods.
#[derive(Clone, Debug)]
pub struct Enum {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether Python may use it.
    pub is_python: bool,
    pub variants: Vec<Variant>,
    pub methods: Vec<Function>,
    /// What a type has to know about its values.
    pub ty: Type,
    /// Where its name stands.
    pub span: Span,
}

/// One of the things that a value of an enum may be.
#[derive(Clone, Debug)]
pub struct Variant {
    pub name: String,
    pub parts: Vec<Param>,
    /// Where its name stands.
    pub span: Span,
}

/// A class with its fields and methods.
#[derive(Clone, Debug)]
pub struct Class {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether it can be raised.
    pub is_error: bool,
    /// Whether Python may use it.
    pub is_python: bool,
    pub fields: Vec<Param>,
    pub methods: Vec<Function>,
    /// Where its name stands.
    pub span: Span,
}

/// A function and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// Whether Python may call it.
    pub is_python: bool,
    /// How much of what it gives may be something that it was given.
    pub keeps: Keeps,
    /// What a method may do with its `self`.
    pub receiver: Option<Mode>,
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

/// How much of a result somebody else has too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// All of it is new.
    Nothing,
    /// It is new, and something in it may not be.
    Inside,
    /// It may be something that the function was given.
    Itself,
}

/// What a function takes, or a class holds, under a name.
#[derive(Clone, Debug)]
pub struct Param {
    pub mode: Mode,
    pub name: String,
    pub ty: Type,
    pub default: Option<Default>,
    /// Where the program writes it, if it does.
    pub span: Option<Span>,
}

/// The value when none is given.
#[derive(Clone, Debug)]
pub struct Default {
    pub value: Expr,
    /// How the program writes it.
    pub written: String,
}

/// Whether other modules may use what has this name.
pub fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}
