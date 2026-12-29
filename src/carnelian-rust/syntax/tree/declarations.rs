//! What stands at the left edge of a file.

use crate::source::Span;
use crate::syntax::tree::{Expr, Stmt};

/// A whole file.
#[derive(Clone, Debug)]
pub struct Module {
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub imports: Vec<Import>,
    pub items: Vec<Item>,
}

/// `from rust.path import names`, or `from .path import names`.
#[derive(Clone, Debug)]
pub struct Import {
    pub origin: Origin,
    /// The crate or the file, and the modules that lead to the names.
    pub path: Vec<Name>,
    pub names: Vec<Imported>,
}

/// Where the path of an import begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `rust.`: at the crates.
    Rust,
    /// `.`: at the folder of the file, or with more points so many folders above it.
    Near(usize),
}

/// `name as alias`.
#[derive(Clone, Debug)]
pub struct Imported {
    pub name: Name,
    pub alias: Option<Name>,
}

impl Imported {
    /// The name that the file knows it by.
    pub fn known_as(&self) -> &Name {
        self.alias.as_ref().unwrap_or(&self.name)
    }
}

/// One declaration.
#[derive(Clone, Debug)]
pub enum Item {
    Class(Class),
    Enum(Enum),
    Function(Function),
    Const(Const),
    Alias(Alias),
}

/// `enum name:` with its variants and methods.
#[derive(Clone, Debug)]
pub struct Enum {
    /// The names behind an `@` above it.
    pub marks: Vec<Name>,
    pub name: Name,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub variants: Vec<Variant>,
    pub methods: Vec<Function>,
}

/// One of the things that a value of an enum may be, with what it holds then.
#[derive(Clone, Debug)]
pub struct Variant {
    pub name: Name,
    pub parts: Vec<Param>,
}

/// `name: type = value`, for the whole file.
#[derive(Clone, Debug)]
pub struct Const {
    pub name: Name,
    pub ty: Option<TypeName>,
    pub value: Expr,
}

/// `type name = type`.
#[derive(Clone, Debug)]
pub struct Alias {
    pub name: Name,
    pub ty: TypeName,
}

impl Item {
    /// The names behind an `@` above it.
    pub fn marks(&self) -> &[Name] {
        match self {
            Item::Class(class) => &class.marks,
            Item::Enum(one) => &one.marks,
            Item::Function(function) => &function.marks,
            Item::Const(_) | Item::Alias(_) => &[],
        }
    }

    /// The name it declares.
    pub fn name(&self) -> &Name {
        match self {
            Item::Class(class) => &class.name,
            Item::Enum(one) => &one.name,
            Item::Function(function) => &function.name,
            Item::Const(one) => &one.name,
            Item::Alias(one) => &one.name,
        }
    }
}

/// A name, and where it was written.
#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// `class name(base):` with its fields and methods.
#[derive(Clone, Debug)]
pub struct Class {
    /// The names behind an `@` above it.
    pub marks: Vec<Name>,
    pub name: Name,
    pub base: Option<Name>,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub fields: Vec<Param>,
    pub methods: Vec<Function>,
}

/// `def name(params) -> gives raises errors:` and its body.
#[derive(Clone, Debug)]
pub struct Function {
    /// The names behind an `@` above it.
    pub marks: Vec<Name>,
    pub name: Name,
    /// The `self` of a method.
    pub receiver: Option<Receiver>,
    pub params: Vec<Param>,
    /// The type after `->`; without one the function gives nothing.
    pub gives: Option<TypeName>,
    /// The errors after `raises`.
    pub raises: Vec<Name>,
    /// The text that says what it does.
    pub doc: Option<String>,
    pub body: Vec<Stmt>,
}

/// `self` or `mutable self`.
#[derive(Clone, Debug)]
pub struct Receiver {
    pub mode: Mode,
    pub span: Span,
}

/// What a function may do with what it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Only look at it.
    #[default]
    Read,
    /// `mutable`: change it, so that the caller sees it.
    Mutable,
    /// `take`: keep it.
    Take,
}

/// `name: type = default`, a parameter or a field.
#[derive(Clone, Debug)]
pub struct Param {
    pub mode: Mode,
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
    /// Whether `| None` stands behind it.
    pub or_none: bool,
}
