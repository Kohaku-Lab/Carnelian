//! What a crate offers, in the words of the language.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::imports::rustdoc;
use crate::imports::shapes::Shape;
use crate::imports::summary;
use crate::imports::Json;

/// The crates that a program takes names from, each by its name.
pub type Apis = BTreeMap<String, Result<Api, Missing>>;

/// The name of what Rust brings along.
pub const STANDARD: &str = "std";
/// The name of Carnelian's standard library crate.
pub const LIBRARY: &str = "carnelian_std";

/// Why nobody knows what a crate offers.
#[derive(Clone, Debug)]
pub struct Missing {
    pub message: String,
    /// What to do about it, and how that is written.
    pub repair: Option<(&'static str, String)>,
}

/// The public items of a crate, by the path that Rust knows them by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Api {
    pub items: BTreeMap<String, Item>,
    /// Which types have a trait, as far as the crate says it.
    pub impls: Vec<Impl>,
    /// The path that a program can use for the one where something is written.
    pub known_as: BTreeMap<String, String>,
}

/// Something that a crate offers.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Type(RustType),
    /// A trait, with the functions that each type with it has.
    Trait(BTreeMap<String, Callable>),
    /// A function, or why the language cannot call it.
    Function(Callable),
    /// Another name for a type, in the project itself.
    Alias(Shape),
    /// A value with a name.
    Constant(Shape),
    /// Something else, in words.
    Other(String),
}

/// What a function takes and gives, or why the language cannot call it.
pub type Callable = Result<Signature, String>;

/// A type of a crate.
#[derive(Clone, Debug, PartialEq)]
pub struct RustType {
    pub path: String,
    /// The names of the types that it leaves open, such as the `W` of `BufWriter<W>`.
    pub open: Vec<String>,
    /// Whether it looks into something else, so that it cannot outlive that.
    pub borrows: bool,
    /// Its functions and methods, or why the language cannot call them.
    pub functions: BTreeMap<String, Callable>,
    /// The fields that everybody can read, as they are lent.
    pub fields: BTreeMap<String, Shape>,
    /// What it holds, when it is of the project itself and a program can see all of that.
    pub data: Option<Data>,
}

/// What a type holds, each part with its name. The parts of a tuple have numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    /// The fields of a struct.
    Fields(Vec<(String, Shape)>),
    /// The variants of an enum, each with its own parts.
    Variants(Vec<(String, Vec<(String, Shape)>)>),
}

/// The rule that a type has a trait.
#[derive(Clone, Debug, PartialEq)]
pub struct Impl {
    /// The path of the trait.
    pub of: String,
    pub target: Shape,
    /// What the types that the rule leaves open have to have.
    pub open: Vec<Open>,
    /// What an iterator gives, what `Deref` leads to, or what `From` takes.
    pub item: Option<Shape>,
}

/// A type that is chosen by whoever uses something, and the traits that it needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub name: String,
    pub traits: Vec<String>,
}

/// What a method does with the value that it is called on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    Looks,
    Changes,
    UsesUp,
}

/// What a function takes and gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    /// Nothing when it is called on the type.
    pub receiver: Option<Receiver>,
    /// The names in its own brackets, in the order of Rust.
    pub generics: Vec<String>,
    /// The types that it leaves open, with those of the type that it belongs to.
    pub open: Vec<Open>,
    pub params: Vec<(String, Shape)>,
    pub gives: Shape,
    /// The path of the error that it may give instead.
    pub raises: Option<String>,
    /// Which parameters the result looks into.
    pub lends: Vec<usize>,
    /// Whether the result looks into the value that the method is called on.
    pub lends_itself: bool,
}

impl Signature {
    /// Whether it is called on a value of its type.
    pub fn is_method(&self) -> bool {
        self.receiver.is_some()
    }
}

impl Api {
    /// Reads what rustdoc wrote about a crate, which a program calls `name`, and about those that it shows as
    /// its own. Nothing when that has another form.
    pub fn read(texts: &[String], name: &str) -> Option<Api> {
        let docs = texts.iter().map(|text| Json::read(text)).collect::<Option<Vec<Json>>>()?;
        rustdoc::read(&docs.iter().collect::<Vec<&Json>>(), name, Some(Api::standard()), false)
    }

    /// Reads what rustdoc wrote about the project itself, with what only its own files may use.
    pub fn read_own(text: &str, name: &str) -> Option<Api> {
        rustdoc::read(&[&Json::read(text)?], name, Some(Api::standard()), true)
    }

    /// The other crates that one shows as its own, in what rustdoc wrote about it.
    pub fn shown_whole(text: &str) -> Vec<String> {
        Json::read(text).map(|doc| rustdoc::shown_whole(&doc)).unwrap_or_default()
    }

    /// Reads what rustdoc wrote about the parts of the standard library, of which `std` is the first.
    pub fn read_standard(texts: &[String]) -> Option<Api> {
        let docs = texts.iter().map(|text| Json::read(text)).collect::<Option<Vec<Json>>>()?;
        rustdoc::read(&docs.iter().collect::<Vec<&Json>>(), STANDARD, None, false)
    }

    /// What Rust brings along. It never takes anything back, so a newer Rust has all of it too.
    pub fn standard() -> &'static Api {
        static API: OnceLock<Api> = OnceLock::new();
        API.get_or_init(|| summary::read(summary::STANDARD))
    }

    /// The opaque types that Carnelian's standard library gives to embedded modules.
    pub fn library() -> &'static Api {
        static API: OnceLock<Api> = OnceLock::new();
        API.get_or_init(build_library)
    }

    /// The same as text, for `summary/standard.txt`.
    pub fn summary(&self) -> String {
        summary::write(self)
    }
}

/// Builds the opaque handle API exposed only to embedded standard-library modules.
fn build_library() -> Api {
    let paths = [
        "carnelian_std::sqlite::Handle",
        "carnelian_std::sqlite::CursorHandle",
        "carnelian_std::sqlite::RawError",
    ];
    let traits = ["std::clone::Clone", "std::fmt::Debug", "std::cmp::PartialEq", "std::cmp::Eq"];
    let mut api = Api::default();

    for path in paths {
        api.items.insert(
            path.to_owned(),
            Item::Type(RustType {
                path: path.to_owned(),
                open: Vec::new(),
                borrows: false,
                functions: BTreeMap::new(),
                fields: BTreeMap::new(),
                data: None,
            }),
        );

        for of in traits {
            api.impls.push(Impl {
                of: of.to_owned(),
                target: Shape::Type(path.to_owned(), Vec::new()),
                open: Vec::new(),
                item: None,
            });
        }
    }
    api
}
