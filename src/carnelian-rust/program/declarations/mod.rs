//! What a module holds.

mod causes;
mod fields;
mod needs;
mod rounds;

pub use causes::{Causes, Raised};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::program::{CopiedSpan, Expr, Lent, MethodKind, Mode, Passing, Stmt, Variable};
use crate::source::{SourceFile, Span};
use crate::types::{Type, TypeParam};

pub use needs::{handed, placed, CellView, Moved, MovedAt, Needs, Views};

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
    /// Classes and enums of other files, named with their module paths.
    pub others: Vec<Class>,
    pub other_enums: Vec<Enum>,
    /// Errors of imported functions, including the variant names chosen in their own file.
    pub raised: BTreeMap<String, Raised>,
    /// The additional errors of a cooperative cancellation, by callee.
    pub cleanup: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub causes: Causes,
    /// Slots whose stored callbacks are made for a crate that can run them off-thread.
    pub threaded: BTreeMap<String, BTreeSet<usize>>,
    pub thread_bounds: BTreeSet<String>,
    /// Private versions of functions returning those callbacks.
    pub producers: BTreeMap<String, String>,
    /// The places of the parameters that stay with the caller, by the names of the functions.
    pub lends: BTreeMap<String, BTreeSet<usize>>,
    /// How each borrowed collection uses its cells.
    pub views: Views,
    /// What the functions move of the things that stand right in what they get.
    pub moved: BTreeMap<String, MovedAt>,
    /// The traits of other files that methods belong to, by the names of the type and the method.
    pub brought: BTreeMap<(String, String), String>,
    /// Distinct scalars with the types of their values.
    pub distinct: Vec<(String, Type)>,
    /// The names given to each union in this file.
    pub union_names: BTreeMap<String, Vec<String>>,
    /// Each error set in a callback signature and its local type name.
    pub callback_errors: BTreeMap<Vec<String>, (String, Span)>,
    /// Classes needing `any`, record conversions, or cross-file `Repr`.
    pub any_classes: BTreeSet<String>,
    pub records: BTreeSet<(String, crate::stdlib::Direction)>,
    pub shown: BTreeSet<String>,
    /// The types used for `T: Shown` at call sites.
    pub shown_args: BTreeSet<Type>,
    pub needs: Needs,
    /// Whether Serde collections are needed in this project.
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
    /// Whether a function takes the argument at a place wherever that stands: it only uses the thing while it
    /// runs, and somewhere in the project one stands right in something else.
    pub fn takes_anywhere(&self, function: &str, at: usize, ty: &Type) -> bool {
        self.needs.placed.contains(&ty.to_string())
            && self.lends.get(function).is_some_and(|all| all.contains(&at))
    }

    /// Every function and method, each with the class it belongs to.
    pub fn all_functions(&self) -> impl Iterator<Item = (&Function, Option<&str>)> {
        let methods = self.classes.iter().flat_map(|class| {
            let all = class.maker.iter().chain(&class.methods);
            all.map(|one| (one, Some(class.name.path.as_str())))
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
    pub name: Arc<crate::types::ClassName>,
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
    pub decorators: Vec<(String, Option<String>)>,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// Whether it is a test, which is only there when tests run.
    pub is_test: bool,
    /// Whether Python may call it.
    pub is_python: bool,
    /// Whether others of Python run meanwhile, if the program says that.
    pub releases: Option<bool>,
    /// Whether they do, which the check works out for a function that Python may call.
    pub detaches: bool,
    pub generics: Vec<TypeParam>,
    pub copied_types: BTreeSet<String>,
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
    /// The fields of the classes here that have their things themselves, without a pointer.
    pub own_fields: Arc<BTreeSet<(String, String)>>,
    /// Its variables; those of the parameters come first.
    pub vars: Vec<Variable>,
    pub gives: Type,
    /// What it looks at, when it is a `view`.
    pub lent: Option<Lent>,
    /// For an `own` result, what the caller gets itself, with no pointer to it.
    pub gives_own: Option<Box<Type>>,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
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
    /// Whether the first line says that this is only lent for as long as the function runs.
    pub is_view: bool,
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

/// Whether other modules may use what has this name.
pub fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}
