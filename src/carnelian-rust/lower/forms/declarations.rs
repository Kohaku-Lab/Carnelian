//! A file, its types and its functions.

use std::collections::{BTreeMap, BTreeSet};

use crate::lower::forms::{Binding, Copy, Expr, Helper, Scan, Stmt};
use crate::program::CopiedSpan;
use crate::source::{SourceFile, Span};

/// A standard module, or the Rust path to the file that already defines it.
#[derive(Clone, Debug)]
pub enum Standard {
    Defined(Box<(Module, SourceFile)>),
    Shared(String),
}

/// A Rust file.
#[derive(Clone, Debug)]
pub struct Module {
    /// Whether nobody keeps the `.crn` file, so that no message may name it.
    pub stands_alone: bool,
    pub library: BTreeMap<String, Standard>,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Helpers whose types the file shows to others.
    pub shows: Vec<&'static str>,
    /// The traits of other files whose methods it calls.
    pub uses: Vec<String>,
    /// Distinct scalar names and the Rust types inside them.
    pub distinct: Vec<(String, String, bool)>,
    /// Short names for signatures shared by several declarations.
    pub callbacks: Vec<(String, String)>,
    pub shown_distinct: BTreeSet<String>,
    pub consts: Vec<Const>,
    pub contracts: Vec<Contract>,
    pub added: Vec<Added>,
    pub kinds: Vec<Kinds>,
    /// Every class with its immediate parent, by Rust path.
    pub parents: Option<BTreeMap<String, String>>,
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
    /// What its lines copy, in their order, and how often they ask for a copy with `clone`.
    pub copies: Vec<Copy>,
    /// Text indices that walk UTF-8 characters from the start.
    pub scans: Vec<Scan>,
    pub clones: usize,
    /// Shifted span ranges for code copied from ancestor classes in other files.
    pub copied: Vec<CopiedSpan>,
}

impl Module {
    /// Resolves a span to its original source file and span, accounting for copied ancestor methods.
    pub fn resolve_span<'a>(&'a self, span: Span, file: &'a SourceFile) -> (&'a SourceFile, Span) {
        self.copied.iter().find_map(|entry| entry.resolve(span)).unwrap_or((file, span))
    }

    /// Maps a shifted span back to its own-file span (or the subclass span for foreign copies).
    pub fn own_span(&self, span: Span, own_name: &str) -> Span {
        let Some(entry) = self.copied.iter().find(|entry| entry.resolve(span).is_some()) else {
            return span;
        };
        match entry.resolve(span) {
            Some((source, orig)) if source.name == own_name => orig,
            _ => entry.class_span(),
        }
    }

    /// Whether this module holds any code originating from a file other than `own_name`.
    pub fn has_foreign_copied(&self, own_name: &str) -> bool {
        self.copied.iter().any(|entry| entry.has_foreign(own_name))
    }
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
    pub consts: Vec<Const>,
    pub fields: Vec<Field>,
    /// What makes one, if that does more than to take its fields.
    pub maker: Option<Function>,
    /// What `new` takes for one that nothing is said about, if there is a value for each.
    pub defaults: Option<Vec<Expr>>,
    /// The traits that Rust derives for it.
    pub can: Vec<String>,
    /// Names of fields holding `Option<Box<Self>>` (requiring iterative `Drop`, `Clone`, `PartialEq`).
    pub self_boxed: Vec<String>,
    /// Whether structural `PartialEq` is generated (iteratively when `self_boxed` is non-empty).
    pub auto_eq: bool,
    pub abilities: Abilities,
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
    /// Whether this container class constant directly forwards to an ancestor's accessor.
    pub is_forward: bool,
    pub span: Span,
}

/// What a type has besides its own methods.
#[derive(Clone, Debug)]
pub struct Abilities {
    pub name: String,
    /// `<T: Clone>` and `<T>`, or nothing.
    pub generics: String,
    pub args: String,
    /// The same as `args`, with what a dict or a set in a field needs of its keys.
    pub holds: String,
    /// The traits of the program, each with the methods that are for it.
    pub contracts: Vec<(String, Vec<Function>)>,
    /// Whether comparison methods take their second argument by value.
    pub is_plain: bool,
    /// Whether the program says when two are equal.
    pub says_equal: bool,
    /// Whether it is an error, which every error of Rust can write.
    pub is_error: bool,
    /// Whether it says how a dict finds it.
    pub says_hash: bool,
    /// Whether it says which of two comes first, and Rust can know that, too.
    pub says_less: bool,
    /// Whether it says itself what `<=` does.
    pub says_at_most: bool,
    pub says_text: bool,
    pub says_repr: bool,
    pub span: Span,
}

/// `trait name { methods }`.
#[derive(Clone, Debug)]
pub struct Contract {
    pub public: bool,
    pub name: String,
    pub doc: Option<String>,
    /// The methods without lines.
    pub needed: Vec<Function>,
    pub methods: Vec<Function>,
    /// Whether there may be a value of any type that has it.
    pub has_any: bool,
    pub span: Span,
}

/// Methods that a type gets which is not of this file.
#[derive(Clone, Debug)]
pub struct Added {
    /// The trait that they belong to.
    pub name: String,
    /// Whether that trait is only there for them.
    pub is_own: bool,
    /// The type.
    pub of: String,
    pub methods: Vec<Function>,
    pub span: Span,
}

/// The trait of a class of which the program says `any`, and every kind of that class.
#[derive(Clone, Debug)]
pub struct Kinds {
    pub public: bool,
    /// Whether this file defines the trait itself, or only implements one from another file.
    pub defines: bool,
    pub name: String,
    /// The name of the class.
    pub of: String,
    /// The traits that every kind of it has besides.
    pub above: Vec<String>,
    /// The name of each field, what gives a look at it, and whether that is a copy.
    pub fields: Vec<(String, String, bool)>,
    pub methods: Vec<Function>,
    /// The name of each kind, and where that stands.
    pub kinds: Vec<(String, Span)>,
    pub span: Span,
}

/// `enum name { variants }`.
#[derive(Clone, Debug)]
pub struct Enum {
    /// Rust names and the defining module of a shared union.
    pub union: Option<Union>,
    pub public: bool,
    pub name: String,
    /// Its name in the program.
    pub written: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The traits that Rust derives for it.
    pub can: Vec<String>,
    pub abilities: Abilities,
    pub consts: Vec<Const>,
    pub variants: Vec<Variant>,
    /// Whether the program writes one as text.
    pub is_shown: bool,
    pub methods: Vec<Function>,
    pub span: Span,
}

/// A union's names in Rust and whether its numbers need mixed comparison.
#[derive(Clone, Debug, Default)]
pub struct Union {
    pub aliases: Vec<String>,
    pub from: Option<String>,
    pub compare_numbers: bool,
    pub hash_numbers: bool,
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
    /// Whether this field's type is `Copy` in Rust.
    pub is_plain: bool,
    /// Its value in each new object, if `new` does not take one.
    pub value: Option<Expr>,
    pub span: Span,
}

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug)]
pub struct Function {
    pub decorators: Vec<String>,
    pub public: bool,
    pub name: String,
    pub written: String,
    /// `<T: Clone>`, or nothing.
    pub generics: String,
    /// Whether it may be there without anybody calling it.
    pub is_spare: bool,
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
