//! Types of Rust that the language has something for.

use crate::imports::public::Doc;
use crate::imports::signatures::has_choice;
use crate::imports::Json;

/// The type of a parameter or of a result. The language says less, and Rust needs to know the rest.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `()`
    Nothing,
    Bool,
    Float,
    /// An int of Rust, by its name. The language has one that goes as far as `i64`.
    Int(String),
    /// `&str`
    Text,
    /// `String`
    OwnText,
    /// `&[T]`
    Items(Box<Shape>),
    /// `Vec<T>`
    List(Box<Shape>),
    Maybe(Box<Shape>),
    /// A type of the crate, by its path.
    Type(String),
    /// `&T` of such a type.
    TypeRef(String),
}

impl Shape {
    /// Whether whoever gets it keeps it.
    pub fn is_kept(&self) -> bool {
        match self {
            Shape::OwnText | Shape::List(_) | Shape::Type(_) => true,
            Shape::Maybe(inner) => inner.is_kept(),
            _ => false,
        }
    }

    /// Whether it is an int that is not the one of the language.
    pub fn is_other_int(&self) -> bool {
        matches!(self, Shape::Int(name) if name != "i64")
    }
}

/// The ints whose values all fit into `i64`, or do so on every machine that there is.
const INTS: [&str; 9] = ["i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "usize"];

/// The shape of a type, or the words for one that the language has nothing for. `me` is what `Self` is.
pub fn shape(doc: &Doc, ty: &Json, me: Option<&str>) -> Result<Shape, String> {
    let (kind, inner) = ty.only();

    match kind {
        "" => Ok(Shape::Nothing),
        "primitive" => primitive(inner.text()),
        "tuple" if inner.items().is_empty() => Ok(Shape::Nothing),
        "borrowed_ref" => borrowed(doc, inner, me),
        "resolved_path" => named(doc, inner, me),

        "generic" => match (inner.text(), me) {
            ("Self", Some(path)) => Ok(Shape::Type(path.to_owned())),
            _ => Err("a type that is chosen by the call".to_owned()),
        },
        "impl_trait" => Err("a type that is chosen by the call".to_owned()),
        "tuple" => Err("a tuple".to_owned()),
        "array" => Err("an array".to_owned()),
        "function_pointer" => Err("a function".to_owned()),
        _ => Err("a type that the language does not have".to_owned()),
    }
}

/// A type that Rust has by itself.
fn primitive(name: &str) -> Result<Shape, String> {
    match name {
        "bool" => Ok(Shape::Bool),
        "f64" => Ok(Shape::Float),
        _ if INTS.contains(&name) => Ok(Shape::Int(name.to_owned())),
        _ => Err(format!("`{name}`")),
    }
}

/// `&T`.
fn borrowed(doc: &Doc, inner: &Json, me: Option<&str>) -> Result<Shape, String> {
    if inner.get("is_mutable").is_true() {
        return Err("something that it changes".to_owned());
    }

    let ty = inner.get("type");
    match ty.only() {
        ("primitive", name) if name.text() == "str" => Ok(Shape::Text),
        ("slice", item) => Ok(Shape::Items(Box::new(plain(shape(doc, item, me)?)?))),
        _ => match shape(doc, ty, me)? {
            Shape::Type(path) => Ok(Shape::TypeRef(path)),
            _ => Err("a reference that the language does not have".to_owned()),
        },
    }
}

/// A type with a name: one that every program knows, or one of the crate.
fn named(doc: &Doc, inner: &Json, me: Option<&str>) -> Result<Shape, String> {
    let name = inner.get("path").text();
    let name = name.rsplit("::").next().unwrap_or(name);
    let args = inner.get("args").get("angle_bracketed").get("args").items();
    let types: Vec<&Json> =
        args.iter().map(|arg| arg.get("type")).filter(|ty| **ty != Json::Null).collect();

    // One of the crate.
    if let Some(path) = doc.paths.get(&inner.get("id").number()) {
        let item = doc.item(inner.get("id"));
        let is_chosen =
            item.is_some_and(|one| has_choice(one.get("inner").only().1.get("generics")));
        return match types.is_empty() && !is_chosen {
            true => Ok(Shape::Type(path.clone())),
            false => Err(format!("`{name}` of another type")),
        };
    }

    match (name, types.as_slice()) {
        ("String", []) => Ok(Shape::OwnText),
        ("Option", [ty]) => match shape(doc, ty, me)? {
            Shape::Maybe(_) | Shape::Nothing => Err("an `Option` that says two things".to_owned()),
            inner => Ok(Shape::Maybe(Box::new(inner))),
        },
        ("Vec", [ty]) => Ok(Shape::List(Box::new(plain(shape(doc, ty, me)?)?))),
        _ => Err(format!("`{name}`")),
    }
}

/// An item of a list, which has to be the same in the language and in Rust.
fn plain(item: Shape) -> Result<Shape, String> {
    match item {
        Shape::Bool | Shape::Float | Shape::OwnText | Shape::Type(_) => Ok(item),
        Shape::Int(name) if name == "i64" => Ok(Shape::Int(name)),
        _ => Err("a list of something that the language keeps in another way".to_owned()),
    }
}
