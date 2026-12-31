//! The types and functions of a file.

use crate::form::rust::{Expr, Rounds, Stmt};
use crate::source::Span;

/// `struct name { fields }`, with a function `new` that takes a value for each field.
#[derive(Clone, Debug)]
pub struct Struct {
    pub public: bool,
    pub name: String,
    pub data: String,
    /// Its name in the program.
    pub written: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub consts: Vec<Const>,
    pub fields: Vec<Field>,
    pub record: Record,
    /// What makes one, if that does more than to take its fields.
    pub maker: Option<Function>,
    /// Whether this constructor gives the data before anybody asks for a handle.
    pub makes_data: bool,
    pub ordered_fields: bool,
    /// What `new` takes for one that nothing is said about, if there is a value for each.
    pub defaults: Option<Vec<Expr>>,
    /// The traits that Rust derives for it.
    pub can: Vec<String>,
    /// Optional links to another instance of this class.
    pub links: Vec<String>,
    pub rounds: Rounds,
    /// Whether equality compares the fields of the object.
    pub auto_eq: bool,
    pub abilities: Abilities,
    /// Whether it is an error, which has a cause and can be shown.
    pub is_error: bool,
    pub local_cause: bool,
    /// Whether everybody who has one shares it. What it holds is a struct of its own then.
    pub is_shared: bool,
    /// Whether it has something itself, for which names have to be known.
    pub owns_parts: bool,
    /// Whether the program writes one as text.
    pub is_shown: bool,
    /// Whether another file formats this class via `crn::Repr`.
    pub is_cross_shown: bool,
    pub methods: Vec<Function>,
    pub span: Span,
}

/// The record conversions requested for one type.
#[derive(Clone, Debug, Default)]
pub struct Record {
    pub from_json: bool,
    pub to_json: bool,
    pub from_csv: bool,
    pub to_csv: bool,
    pub parser: Option<&'static str>,
    pub fields: Vec<RecordField>,
}

/// One public field as named in input and in generated Rust.
#[derive(Clone, Debug)]
pub struct RecordField {
    pub name: String,
    pub rust: String,
    pub default: Option<Expr>,
    pub optional: bool,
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
    /// Whether the initializer keeps a pointer on its first thread.
    pub thread_local: bool,
    /// Whether all threads have the same one when the crate is built for Python.
    pub for_python: bool,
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
    /// What tells two objects apart, for a pointer. The same one is equal to itself wherever it is kept.
    pub place: Option<&'static str>,
    /// Open types copied by the equality method.
    pub equal_apart: Vec<String>,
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
    /// Whether everybody who has such an object shares it, so that a field has to be looked up in it.
    pub is_shared: bool,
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
    /// Whether something in one may lead back to it.
    pub goes_round: bool,
    pub record: Record,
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
    pub aliases: Vec<String>,
    pub cleanup: bool,
    pub public: bool,
    pub name: String,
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
    /// The name of a local variable or parameter that holds its value.
    pub local: String,
    /// Its name in the program.
    pub written: String,
    pub ty: String,
    /// Whether this field's type is `Copy` in Rust.
    pub is_plain: bool,
    pub is_number: bool,
    /// Expression wrapping a reference to this field for `Repr` when it directly contains `bytes`.
    pub repr_expr: Option<Expr>,
    /// Its value in each new object, if `new` does not take one.
    pub value: Option<Expr>,
    pub span: Span,
}

impl Field {
    /// `name: local`, or `name` where both are the same.
    pub fn with_local(&self) -> String {
        match self.name == self.local {
            true => self.name.clone(),
            false => format!("{}: {}", self.name, self.local),
        }
    }
}

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug, Default)]
pub struct Function {
    pub producer: Option<(String, String)>,
    pub is_async: bool,
    pub decorators: Vec<String>,
    /// The stored callback of a decorated function.
    pub wrapped: Option<String>,
    pub public: bool,
    pub name: String,
    pub written: String,
    /// `<T: Clone>`, or nothing.
    pub generics: String,
    /// Open types whose contents this function copies.
    pub apart: Vec<String>,
    /// Whether it may be there without anybody calling it.
    pub is_spare: bool,
    pub doc: Option<String>,
    /// The `&self` or `&mut self` of a method.
    pub receiver: Option<&'static str>,
    /// The object as a parameter, where a method takes it wherever it stands.
    pub anywhere: Option<Param>,
    pub params: Vec<Param>,
    pub gives: Option<String>,
    /// Whether what it gives is a `Result`.
    pub raises: bool,
    /// Whether a value may be replaced before anybody looks at it, because something could fail between.
    pub is_replaced: bool,
    /// Whether `cargo test` runs it.
    pub is_test: bool,
    /// Whether the function or any of its parameters or locals has an uppercase ASCII letter.
    pub has_upper: bool,
    /// Whether any generic type parameter does not start with an uppercase ASCII letter.
    pub has_lower_type: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `[mut ]name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub mutable: bool,
    pub name: String,
    pub ty: String,
}
