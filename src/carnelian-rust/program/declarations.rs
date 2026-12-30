//! What a module holds.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use crate::program::{
    CopiedSpan, Expr, Keeps, Lent, MethodKind, Mode, Passing, Relink, Stmt, VarId, Variable,
};
use crate::source::{SourceFile, Span};
use crate::types::{Type, TypeParam};

/// The standard library modules reachable from a file, each with its source.
pub type Library = BTreeMap<String, Arc<(Program, SourceFile)>>;

/// A whole module.
#[derive(Clone, Debug, Default)]
pub struct Program {
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The types of crates that have a name here, with the path of each.
    pub imports: BTreeMap<String, String>,
    pub library: Library,
    /// The classes and enums of other files that are known here, without their methods. The name of each
    /// has the path to its file before it.
    pub others: Vec<Class>,
    pub other_enums: Vec<Enum>,
    /// The types for the errors of the functions of other files that raise several, by the names of these.
    pub sets: BTreeMap<String, String>,
    /// The traits of other files that methods belong to, by the names of the type and the method.
    pub brought: BTreeMap<(String, String), String>,
    /// Distinct scalars with the types of their values.
    pub distinct: Vec<(String, Type)>,
    /// The names given to each union in this file.
    pub union_names: BTreeMap<String, Vec<String>>,
    /// The classes of this file that need a trait for `any`, because this or another file uses it.
    pub any_classes: BTreeSet<String>,
    /// Classes that are read from or written to records in this file.
    pub records: BTreeSet<(String, crate::stdlib::Direction)>,
    /// Classes formatted via `crn::Repr` here or in another file that imports this one.
    pub shown: BTreeSet<String>,
    /// Whether runtime type tests need dynamic dispatch in this project.
    pub tests_types: bool,
    /// Whether Rust reads or writes an ordered collection through Serde.
    pub serde_collections: bool,
    /// Shifted span ranges for code copied from ancestor classes in other files.
    pub copied: Vec<CopiedSpan>,
    pub consts: Vec<Const>,
    pub traits: Vec<Trait>,
    pub added: Vec<Added>,
    pub classes: Vec<Class>,
    pub enums: Vec<Enum>,
    pub functions: Vec<Function>,
}

impl Program {
    /// Every function and method, each with the class it belongs to.
    pub fn all_functions(&self) -> impl Iterator<Item = (&Function, Option<&str>)> {
        let methods = self.classes.iter().flat_map(|class| {
            let all = class.maker.iter().chain(&class.methods);
            all.map(|one| (one, Some(class.name.as_str())))
        });
        let of_traits = self.traits.iter().flat_map(|one| {
            one.needed.iter().chain(&one.methods).map(|one_of| (one_of, Some(one.name.as_str())))
        });

        let added = self
            .added
            .iter()
            .flat_map(|one| one.methods.iter().map(|method| (method, Some(one.key.as_str()))));
        let of_enums = self
            .enums
            .iter()
            .flat_map(|one| one.methods.iter().map(|method| (method, Some(one.name.as_str()))));

        self.functions
            .iter()
            .map(|one| (one, None))
            .chain(methods)
            .chain(of_enums)
            .chain(of_traits)
            .chain(added)
    }
}

/// What a type says itself, where Rust or the language would do it in some way of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Says {
    pub equal: bool,
    /// It has a number for a dict to find it by.
    pub hash: bool,
    pub less: bool,
    /// It says what `<=` does, too.
    pub at_most: bool,
    pub text: bool,
    pub repr: bool,
}

/// What a type has to be able to do.
#[derive(Clone, Debug)]
pub struct Trait {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The methods that a type brings along, without their lines.
    pub needed: Vec<Function>,
    pub methods: Vec<Function>,
    /// Whether a method takes or gives another value of the very type that has it.
    pub has_self: bool,
    /// Where its name stands.
    pub span: Span,
}

/// Methods that a type of the language or of a crate gets.
#[derive(Clone, Debug)]
pub struct Added {
    /// The name under which they are known.
    pub key: String,
    pub ty: Type,
    /// The trait that they are for, if they are for one.
    pub contract: Option<String>,
    pub methods: Vec<Function>,
    /// Where the name of the type stands.
    pub span: Span,
}

/// A value that has a name in the whole file.
#[derive(Clone, Debug)]
pub struct Const {
    pub name: String,
    pub value: Expr,
    pub vars: Vec<Variable>,
    /// Where its name stands.
    pub span: Span,
}

/// An enum with its variants and methods.
#[derive(Clone, Debug, Default)]
pub struct Enum {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether Python may use it.
    pub is_python: bool,
    /// The traits of Rust that it asks for, and those of the program that it has.
    pub derives: Vec<String>,
    pub kept: BTreeSet<String>,
    /// Whether two of them can be compared.
    pub is_equal: bool,
    pub says: Says,
    pub consts: Vec<Const>,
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
    /// Whether others of Python run while one of its methods does, if the program says that.
    pub releases: Option<bool>,
    /// The types that it leaves open.
    pub generics: Vec<TypeParam>,
    /// The traits of Rust that it asks for, and those of the program that it has.
    pub derives: Vec<String>,
    pub kept: BTreeSet<String>,
    /// The class that it is a kind of.
    pub parent: Option<String>,
    pub consts: Vec<Const>,
    pub fields: Vec<Param>,
    /// What makes one, if the class says that itself.
    pub maker: Option<Function>,
    /// Whether two of them can be compared.
    pub is_equal: bool,
    pub says: Says,
    pub methods: Vec<Function>,
    /// Where its name stands.
    pub span: Span,
}

/// A function and its body.
#[derive(Clone, Debug, std::default::Default)]
pub struct Function {
    pub is_async: bool,
    pub name: String,
    pub decorators: Vec<String>,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// Whether it is a test, which is only there when tests run.
    pub is_test: bool,
    /// Whether Python may call it.
    pub is_python: bool,
    /// Whether others of Python run meanwhile, if the program says that.
    pub releases: Option<bool>,
    /// How much of what it gives may be something that it was given.
    pub keeps: Keeps,
    /// The types that it leaves open.
    pub generics: Vec<TypeParam>,
    /// Whether it is an `__enter__` that gives the object itself.
    pub gives_itself: bool,
    /// Whether it is that of another class, and may be there without anybody calling it.
    pub is_spare: bool,
    /// The original method name when this is an internal copy made for a `super()` call.
    pub above_of: Option<String>,
    /// The trait of the program that a method is for.
    pub contract: Option<String>,
    /// Whether this method is an instance method, `@staticmethod`, or `@classmethod`.
    pub method_kind: MethodKind,
    /// What a method may do with its `self`.
    pub receiver: Option<Mode>,
    pub params: Vec<Param>,
    /// Its variables; those of the parameters come first.
    pub vars: Vec<Variable>,
    pub gives: Type,
    /// What it looks at, when it is a `view`.
    pub lent: Option<Lent>,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    /// Locals lowered as reborrowed mutable cursors (`&mut T`).
    pub cursors: HashSet<VarId>,
    /// In-place linked-list relinking loops lowered via `.take()`.
    pub relinks: Vec<Relink>,
    pub body: Vec<Stmt>,
    /// Where its name stands.
    pub span: Span,
}

/// What a function takes, or a class holds, under a name.
#[derive(Clone, Debug)]
pub struct Param {
    pub mode: Mode,
    pub passing: Passing,
    pub name: String,
    pub ty: Type,
    /// Whether the type was left open, so that even a small value is lent.
    pub is_open: bool,
    /// Whether this optional field breaks a recursive type cycle and is stored as `Option<Box<T>>`.
    pub boxed: bool,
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

impl Param {
    /// Whether a field is none of what makes an object: it stays in its file, and has a value by itself.
    pub fn is_hidden(&self) -> bool {
        !is_public(&self.name) && self.default.is_some()
    }
}

impl Class {
    /// Whether the caller must fill private fields in sequence with the public ones.
    pub fn ordered_fields(&self) -> bool {
        !self.is_error
            && self.maker.is_none()
            && self.fields.iter().any(|field| {
                !is_public(&field.name)
                    && field.default.as_ref().is_some_and(|default| {
                        matches!(default.value.kind, crate::program::ExprKind::Call { .. })
                    })
            })
    }

    /// The places of the fields that are none of what makes an object.
    pub fn hidden(&self) -> Vec<usize> {
        let fields = self.fields.iter().enumerate();
        let hidden = fields.filter(|(_, field)| !self.is_error && field.is_hidden());
        hidden.map(|(at, _)| at).collect()
    }
}

/// Whether other modules may use what has this name.
pub fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}
