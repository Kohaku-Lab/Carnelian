//! What stands at the left edge of a file.

use crate::source::Span;
use crate::syntax::tree::{Expr, Passing, Stmt};

/// A whole file.
#[derive(Clone, Debug)]
pub struct Module {
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub items: Vec<Item>,
}

/// `export names to python`.
#[derive(Clone, Debug)]
pub struct Export {
    pub names: Vec<Name>,
    /// What `python(release_gil=...)` says.
    pub releases: Option<bool>,
}

/// Names from a Rust crate, the standard library or another file.
#[derive(Clone, Debug)]
pub struct Import {
    pub origin: Origin,
    /// The crate or the file, and the modules that lead to the names.
    pub path: Vec<Name>,
    pub names: Vec<Imported>,
}

/// How Rust calls the project that a file is in.
pub const OWN: &str = "crate";

/// Where the path of an import begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `rust.`: at the crates.
    Rust,
    /// `std.` starts at the standard library.
    Std,
    /// `.`: at the folder of the file, or with more points so many folders above it.
    Near(usize),
}

impl Import {
    /// Whether it is about the Rust of the project itself: `rust.crate`.
    pub fn is_own(&self) -> bool {
        self.origin == Origin::Rust && self.path.first().is_some_and(|one| one.text == OWN)
    }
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
    Trait(Trait),
    Implement(Implement),
}

/// `enum name:` with its variants and methods.
#[derive(Clone, Debug)]
pub struct Enum {
    /// Its name in an `export` line, when Python may use it. The parser leaves that to the lines.
    pub exported: Option<Name>,
    /// The traits of Rust in `@derive(...)`.
    pub derives: Vec<Name>,
    pub name: Name,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub consts: Vec<Const>,
    pub variants: Vec<Variant>,
    pub methods: Vec<Function>,
    /// The traits that it has. Only `implement` gives it some.
    pub contracts: Vec<TypeName>,
}

/// One of the things that a value of an enum may be, with what it holds then.
#[derive(Clone, Debug)]
pub struct Variant {
    pub name: Name,
    pub parts: Vec<Param>,
}

/// `trait name:` with what a type has to be able to do.
#[derive(Clone, Debug)]
pub struct Trait {
    pub name: Name,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The methods that a type has to bring along, which have no lines here.
    pub needed: Vec<Function>,
    /// Those that a type has without saying so.
    pub methods: Vec<Function>,
}

/// `implement contract for target:` or `implement target:`, with methods.
#[derive(Clone, Debug)]
pub struct Implement {
    pub contract: Option<TypeName>,
    pub target: TypeName,
    pub methods: Vec<Function>,
}

/// `name: bound and bound`, a type that is chosen where something is used.
#[derive(Clone, Debug)]
pub struct Generic {
    pub name: Name,
    /// What it has to be able to do.
    pub bounds: Vec<TypeName>,
}

/// `name: type = value`, for the whole file.
#[derive(Clone, Debug)]
pub struct Const {
    pub name: Name,
    pub others: Vec<Name>,
    pub ty: Option<TypeName>,
    pub value: Expr,
}

/// `type name = type`.
#[derive(Clone, Debug)]
pub struct Alias {
    pub name: Name,
    pub distinct: bool,
    pub ty: TypeName,
}

impl Item {
    /// The name it declares.
    pub fn name(&self) -> &Name {
        match self {
            Item::Class(class) => &class.name,
            Item::Enum(one) => &one.name,
            Item::Function(function) => &function.name,
            Item::Const(one) => &one.name,
            Item::Alias(one) => &one.name,
            Item::Trait(one) => &one.name,
            Item::Implement(one) => &one.target.name,
        }
    }
}

/// A name, and where it was written.
#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// `class name[generics](bases):` or `struct name:`, with its fields and methods.
#[derive(Clone, Debug)]
pub struct Class {
    /// Its name in an `export` line, when Python may use it. The parser leaves that to the lines.
    pub exported: Option<Name>,
    /// What `python(release_gil=...)` says in that line, for all of its methods.
    pub releases: Option<bool>,
    /// The traits of Rust in `@derive(...)`.
    pub derives: Vec<Name>,
    pub name: Name,
    pub generics: Vec<Generic>,
    /// The class that it is a kind of, and the traits that it has.
    pub bases: Vec<TypeName>,
    /// The traits that `implement` gives it.
    pub added: Vec<TypeName>,
    /// Whether it is a `struct`, which holds things and nothing else.
    pub is_struct: bool,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub consts: Vec<Const>,
    pub fields: Vec<Param>,
    pub methods: Vec<Function>,
    /// What makes one, if the class says that itself. The parser leaves it among the methods.
    pub maker: Option<Box<Function>>,
}

/// `def name(params) -> gives raises errors:` and its body.
#[derive(Clone, Debug)]
pub struct Function {
    pub is_async: bool,
    /// Functions that wrap this one, outermost first.
    pub decorators: Vec<Name>,
    /// Its name in an `export` line, when Python may use it. The parser leaves that to the lines.
    pub exported: Option<Name>,
    /// What `python(release_gil=...)` says in that line.
    pub releases: Option<bool>,
    pub name: Name,
    pub generics: Vec<Generic>,
    /// Whether `@staticmethod` or `@classmethod` stands above this method.
    pub method_kind: MethodKind,
    /// The `self` or `cls` of a method.
    pub receiver: Option<Receiver>,
    pub params: Vec<Param>,
    /// The type after `->`; without one the function gives nothing.
    pub gives: Option<TypeName>,
    /// The errors after `raises`.
    pub raises: Vec<Name>,
    /// The text that says what it does.
    pub doc: Option<String>,
    pub body: Vec<Stmt>,
    /// The trait that a method is for, when `implement` says so.
    pub contract: Option<Box<TypeName>>,
    /// Whether it is an `__enter__` that gives the object itself, which its lines do not say any more.
    pub gives_itself: bool,
    /// Whether `implement` added it, or `super()` needs it.
    pub is_added: bool,
    /// Whether it is that of another class, which this one has too.
    pub is_copy: bool,
    /// The original method name when this is a `super()` copy from a class above.
    pub above_of: Option<String>,
}

/// Whether a method belongs to an instance, the class itself, or neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MethodKind {
    #[default]
    Instance,
    Static,
    Class,
}

/// `self`, `mutable self`, or `cls`.
#[derive(Clone, Debug)]
pub struct Receiver {
    pub is_cls: bool,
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
    /// `own`: keep it.
    Take,
}

/// `name: type = default`, a parameter or a field.
#[derive(Clone, Debug)]
pub struct Param {
    pub mode: Mode,
    pub passing: Passing,
    pub name: Name,
    pub ty: TypeName,
    pub default: Option<Expr>,
}

/// How a type is written.
#[derive(Clone, Debug)]
pub enum TypeForm {
    /// `list[int]`
    Named,
    /// `any Shape`
    Any,
    /// `int | str`
    Union,
    /// `(int, str) -> bool`, whose parameters are the types in the brackets
    Function { gives: Option<Box<TypeName>>, raises: Vec<Name>, grouped: bool },
    /// An iterator type or the items a producing function gives.
    Iteration { yields: bool, raises: Vec<Name>, grouped: bool },
    /// Nothing at all, where it can be found out.
    LeftOut,
}

/// A type as it was written, such as `list[int]`.
#[derive(Clone, Debug)]
pub struct TypeName {
    pub form: TypeForm,
    pub name: Name,
    /// The types in its brackets.
    pub args: Vec<TypeName>,
    /// Whether `| None` stands behind it.
    pub or_none: bool,
    pub is_view: bool,
    pub is_own: bool,
}
