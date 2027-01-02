//! The types and functions of a file.

use crate::form::rust::{Above, ErrorFamily, Expr, Family, Function, Rounds};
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
    /// All of its fields, those of the classes above first.
    pub fields: Vec<Field>,
    /// The parts that it has from the classes above, the nearest first.
    pub above: Vec<Above>,
    /// Whether others in the project are a kind of it, which make its part themselves.
    pub is_open: bool,
    /// Whether others have it as the one above them, which read its private fields.
    pub is_extended: bool,
    /// Whether all in it can be copied.
    pub is_copied: bool,
    /// The handle to an object of exactly this class. Where it is not open there is no other.
    pub exact: String,
    /// What it is a kind of, the nearest first. An open class is one of itself.
    pub families: Vec<Family>,
    /// The same for an error, which is a value and has no pointer.
    pub error: ErrorFamily,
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
    pub from_sqlite: bool,
    pub to_sqlite: bool,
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
    /// Whether the value has a local handle on each reading thread.
    pub thread_local: bool,
    /// The data from which each thread makes its handle.
    pub initialization: crate::layout::Initialization,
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
    /// The methods that compare with an object of a class above, each with the handle for that.
    pub compared_as: Vec<(&'static str, String)>,
    /// Whether comparison methods take their second argument by value.
    pub is_plain: bool,
    /// Whether the program says when two are equal.
    pub says_equal: bool,
    /// Whether that takes two objects wherever they stand.
    pub equals_in_place: bool,
    /// The open types with what a comparison of the fields needs of them, where Rust would ask for something else.
    pub equal_bounds: Option<String>,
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
    /// Whether that takes an object wherever it stands.
    pub says_in_place: bool,
    /// Whether this is about the handle for any kind of a class.
    pub is_kin: bool,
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
    /// Whether every such value can be copied.
    pub is_copied: bool,
    pub runtime: Option<&'static str>,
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
    /// Whether all in it can be copied.
    pub is_copied: bool,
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
    /// The case for each error, and its type.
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
    /// The way to it from the data, also through the parts from above.
    pub path: String,
    /// The name of a local variable or parameter that holds its value.
    pub local: String,
    /// Its name in the program.
    pub written: String,
    /// The method by which other files read it, if it is private.
    pub reader: String,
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
