//! What a crate offers, in the words of the language.

use std::collections::BTreeMap;

use crate::imports::public::public;
use crate::imports::shapes::Shape;
use crate::imports::Json;

/// The crates that a program takes names from, each by its name.
pub type Apis = BTreeMap<String, Result<Api, Missing>>;

/// Why nobody knows what a crate offers.
#[derive(Clone, Debug)]
pub struct Missing {
    pub message: String,
    /// What to do about it, and how that is written.
    pub repair: Option<(&'static str, String)>,
}

/// The public items of a crate, by the path that Rust knows them by.
#[derive(Clone, Debug, Default)]
pub struct Api {
    pub items: BTreeMap<String, Item>,
}

/// Something that a crate offers.
#[derive(Clone, Debug)]
pub enum Item {
    Type(RustType),
    /// A function, or why the language cannot call it.
    Function(Result<Signature, String>),
    /// Something else, in words.
    Other(&'static str),
}

/// A type of a crate.
#[derive(Clone, Debug)]
pub struct RustType {
    pub path: String,
    /// Whether its values can be copied.
    pub is_clone: bool,
    /// Whether it is an error.
    pub is_error: bool,
    /// Whether several threads can have it, as the cause of an error has to be.
    pub is_shared: bool,
    /// Whether it looks into something else, so that it cannot outlive that.
    pub borrows: bool,
    /// What it gives when it is gone through.
    pub item: Option<Shape>,
    /// Its functions and methods, or why the language cannot call them.
    pub functions: BTreeMap<String, Result<Signature, String>>,
}

/// What a function takes and gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    /// Whether it is called on a value of its type.
    pub is_method: bool,
    pub params: Vec<(String, Shape)>,
    pub gives: Shape,
    /// The path of the error that it may give instead.
    pub raises: Option<String>,
    /// Which parameters the result looks into.
    pub lends: Vec<usize>,
    /// Whether the result looks into the value that the method is called on.
    pub lends_itself: bool,
}

impl Api {
    /// Reads what rustdoc wrote about a crate, which a program calls `name`. Nothing when that has
    /// another form.
    pub fn read(text: &str, name: &str) -> Option<Api> {
        let doc = Json::read(text)?;
        let items = public(&doc, name)?;
        Some(Api { items })
    }
}
