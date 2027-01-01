//! Types as rustdoc writes them.

use crate::imports::rustdoc::aliases::{resolved, types_of};
use crate::imports::rustdoc::docs::{Doc, STAND_IN};
use crate::imports::rustdoc::open::{converted, Scope};
use crate::imports::{Callable, Impl, Json, Shape};

/// The Rust string that a program constructs as a writable destination.
const STRING: &str = "std::string::String";

/// Trait implementations on the explicit destination, not an immutable text value.
pub(super) fn nominal_string(path: &str, mut one: Impl) -> Impl {
    if path == STRING && one.target == Shape::OwnText {
        one.target = Shape::Type(path.into(), vec![]);
    }
    one
}

/// Constructors of empty writable strings. Other functions return ordinary text.
pub(super) fn constructor(path: &str, name: &str, made: &mut Callable) {
    if let Ok(sig) = made {
        if path == STRING && matches!(name, "new" | "with_capacity") && sig.gives == Shape::OwnText
        {
            sig.gives = Shape::Type(path.into(), vec![]);
        }
    }
}

/// The ints of Rust that a program can meet. One that does not fit into `i64` stops it.
const INTS: [&str; 12] =
    ["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize"];

/// The most values in a tuple of the language.
const MOST: usize = 8;

/// The shape of a type, or the words for one that the language has nothing for.
pub fn shape(doc: Doc, ty: &Json, scope: &Scope) -> Result<Shape, String> {
    let (kind, inner) = ty.only();

    match kind {
        "" => Ok(Shape::Nothing),
        "primitive" => primitive(inner.text()),
        "tuple" if inner.items().is_empty() => Ok(Shape::Nothing),
        "tuple" => tuple(doc, inner, scope),
        "borrowed_ref" => borrowed(doc, inner, scope),
        "resolved_path" => named(doc, ty, scope),

        "generic" => scope.meaning(inner.text()),
        "impl_trait" => converted(doc, inner.items(), scope)?.ok_or_else(chosen_by_call),
        "array" if inner.get("type").get("primitive").text() == "u8" => {
            let len = inner.get("len").text().parse().map_err(|_| "an array of unknown length")?;
            Ok(Shape::Array { len, borrowed: false })
        }
        "array" => Err("an array".to_owned()),
        "function_pointer" => Err("a function".to_owned()),
        "dyn_trait" => Err("a value that is any of several".to_owned()),
        _ => Err("a type that the language does not have".to_owned()),
    }
}

/// A borrowed vector result, including one inside `Option`, read as a slice.
pub(super) fn vector_view(doc: Doc, value: &Json, scope: &Scope) -> Option<Shape> {
    let path = value.get("resolved_path");
    let optional = path.get("path").text().rsplit("::").next() == Some("Option");
    let ty = if optional { *types_of(path).first()? } else { value };
    let reference = ty.get("borrowed_ref");
    if reference.get("is_mutable").is_true() {
        return None;
    }

    let list @ Shape::List(_) = shape(doc, reference.get("type"), scope).ok()? else { return None };
    let view = Shape::Seen(Box::new(list));
    Some(if optional { Shape::Maybe(Box::new(view)) } else { view })
}

/// The words for a type that only the call knows.
pub fn chosen_by_call() -> String {
    "a type that is chosen by the call".to_owned()
}

/// A type that Rust has by itself.
fn primitive(name: &str) -> Result<Shape, String> {
    match name {
        "never" => Ok(Shape::Type("std::convert::Infallible".to_owned(), Vec::new())),
        "bool" => Ok(Shape::Bool),
        "char" => Ok(Shape::Char),
        "f64" => Ok(Shape::Float),
        "f32" => Ok(Shape::SmallFloat),
        _ if INTS.contains(&name) => Ok(Shape::Int(name.to_owned())),
        _ => Err(format!("`{name}`")),
    }
}

/// `(A, B)`.
fn tuple(doc: Doc, inner: &Json, scope: &Scope) -> Result<Shape, String> {
    let parts = inner.items().iter().map(|one| shape(doc, one, scope));
    let parts = parts.collect::<Result<Vec<Shape>, String>>()?;

    let is_strange = |one: &Shape| matches!(one, Shape::Nothing | Shape::Maybe(_));
    match parts.len() > MOST || parts.iter().any(is_strange) {
        true => Err("a tuple of things that the language keeps in another way".to_owned()),
        false => Ok(Shape::Tuple(parts)),
    }
}

/// `&T` or `&mut T`.
fn borrowed(doc: Doc, inner: &Json, scope: &Scope) -> Result<Shape, String> {
    let ty = inner.get("type");
    if inner.get("is_mutable").is_true() {
        return match shape(doc, ty, scope) {
            Ok(Shape::Type(path, args)) => Ok(Shape::TypeMut(path, args)),
            _ => Err("something that it changes".to_owned()),
        };
    }

    match ty.only() {
        ("primitive", name) if name.text() == "str" => return Ok(Shape::Text),
        ("slice", item) if item.get("primitive").text() == "u8" => return Ok(Shape::Bytes),
        ("slice", item) => return Ok(Shape::Items(Box::new(plain(shape(doc, item, scope)?)?))),
        _ => {}
    }

    match shape(doc, ty, scope)? {
        Shape::Type(path, _) if path == "std::path::Path" => Ok(Shape::Path),
        Shape::Type(path, args) => Ok(Shape::TypeRef(path, args)),
        Shape::Open(name) => Ok(Shape::OpenRef(name)),
        Shape::OwnText | Shape::Text => Ok(Shape::Text),
        Shape::OwnBytes => Ok(Shape::Bytes),
        Shape::Array { len, .. } => Ok(Shape::Array { len, borrowed: true }),
        _ => Err("a reference that the language does not have".to_owned()),
    }
}

/// A copy-on-write string or byte slice from the standard library.
fn cow(doc: Doc, path: &Json, ty: &Json) -> Result<Shape, String> {
    if doc.written_at(path.get("id")).as_deref() == Some("alloc::borrow::Cow") {
        if ty.get("primitive").text() == "str" {
            return Ok(Shape::EitherText);
        }
        if ty.get("slice").get("primitive").text() == "u8" {
            return Ok(Shape::EitherBytes);
        }
    }
    Err("`Cow`".to_owned())
}

/// What is given where `AsRef<T>` is asked for.
pub(super) fn as_ref(doc: Doc, ty: &Json) -> Option<Shape> {
    if ty.get("primitive").text() == "str" {
        return Some(Shape::Text);
    }
    if ty.get("slice").get("primitive").text() == "u8" {
        return Some(Shape::Bytes);
    }

    let path = doc.path(ty.get("resolved_path").get("id"))?;
    ["std::path::Path", "std::ffi::OsStr", "std::ffi::os_str::OsStr"]
        .contains(&path.as_str())
        .then_some(Shape::Text)
}

/// A type with a name: one that every program knows, or one of a crate.
fn named(doc: Doc, ty: &Json, scope: &Scope) -> Result<Shape, String> {
    let original = ty.get("resolved_path").get("id");
    let ty = resolved(doc, ty);
    let inner = ty.get("resolved_path");
    if *inner == Json::Null {
        return shape(doc, &ty, scope);
    }

    let name = inner.get("path").text();
    let name = name.rsplit("::").next().unwrap_or(name);
    let of = doc.item(inner.get("id")).map(|(_, item)| item.get("docs").text());
    if doc.is_own() && of == Some(STAND_IN) {
        return Err(format!("`{name}`, which is of a `.crn` file"));
    }

    let types = types_of(inner);
    let written = doc.written_at(inner.get("id"));
    let special = matches!(written.as_deref(), Some("alloc::vec::Vec" | "alloc::boxed::Box"));
    if matches!(name, "Vec" | "Box") && (!special || types.len() > 1) {
        return public_type(doc, inner, name, &types, scope, original == inner.get("id"));
    }

    match (name, types.first()) {
        (_, None) if written.as_deref() == Some("alloc::string::String") => {
            return Ok(Shape::OwnText)
        }
        ("Option", Some(ty)) => {
            return match shape(doc, ty, scope)? {
                Shape::Maybe(_) | Shape::Nothing => {
                    Err("an `Option` that says two things".to_owned())
                }
                inner => Ok(Shape::Maybe(Box::new(inner))),
            }
        }

        ("Vec", Some(ty)) if ty.get("primitive").text() == "u8" => return Ok(Shape::OwnBytes),
        ("Vec", Some(ty)) => return Ok(Shape::List(Box::new(plain(shape(doc, ty, scope)?)?))),
        ("Cow", Some(ty)) => return cow(doc, inner, ty),
        (_, None) if doc.is_buffer(inner.get("id")) => return Ok(Shape::Buffer),
        ("Box" | "Rc" | "Cow" | "Pin", _) => return Err(format!("`{name}`")),
        _ => {}
    }

    public_type(doc, inner, name, &types, scope, original == inner.get("id"))
}

/// A type with the parameters that the public constructor exposes.
fn public_type(
    doc: Doc,
    inner: &Json,
    name: &str,
    types: &[&Json],
    scope: &Scope,
    direct: bool,
) -> Result<Shape, String> {
    let path = doc.path(inner.get("id")).ok_or_else(|| format!("`{name}`"))?;
    let count = match doc.item(inner.get("id")) {
        None => super::defaults::standard_count(doc, &path, types),
        Some((owner, item)) => {
            let (kind, def) = item.get("inner").only();
            if kind == "type_alias" && !owner.same_part(doc) {
                return Err(format!("`{name}` with a definition from a different crate"));
            }
            let count = said(def);

            if types.len() > count {
                super::defaults::argument_count(doc, owner, def, types, scope, direct)
                    .map_err(|why| format!("`{name}` {why}"))?
            } else {
                count
            }
        }
    };

    let args = types.iter().take(count).map(|ty| super::defaults::argument_shape(doc, ty, scope));
    let mut args = args.collect::<Result<Vec<Shape>, String>>()?;

    if args.len() < count && omitted_units(doc, inner, args.len(), count) {
        args.resize(count, Shape::Nothing);
    }
    match args.len() == count {
        true => Ok(Shape::Type(path, args)),
        false => Err(format!("`{name}` of another type")),
    }
}

/// Whether every omitted argument has a declared unit default.
fn omitted_units(doc: Doc, inner: &Json, start: usize, end: usize) -> bool {
    let Some((_, item)) = doc.item(inner.get("id")) else { return false };
    let params = item.get("inner").only().1.get("generics").get("params").items();
    let mut named = params.iter().filter(|p| p.get("kind").only().0 == "type").skip(start);
    (start..end).all(|_| named.next().is_some_and(defaults_to_unit))
}

/// Parameters of the public type, including unit defaults that calls can refine.
pub(super) fn required(param: &Json) -> bool {
    *param.get("kind").get("type").get("default") == Json::Null || defaults_to_unit(param)
}

/// Whether the type argument can be omitted in favour of `()`.
pub(super) fn defaults_to_unit(param: &Json) -> bool {
    let default = param.get("kind").get("type").get("default");
    default.only().0 == "tuple" && default.get("tuple").items().is_empty()
}

/// The argument tuple and the state required of an HTTP handler.
pub(super) fn handler(doc: Doc, of: &Json, scope: &Scope) -> Result<Option<Shape>, String> {
    let types = types_of(of);
    if doc.path(of.get("id")).as_deref() != Some("axum::handler::Handler") {
        return Ok(None);
    }
    let [tuple, state] = types.as_slice() else { return Ok(None) };
    let tuple = Box::new(shape(doc, tuple, scope)?);
    let state = Box::new(shape(doc, state, scope)?);
    Ok(Some(Shape::Handler(tuple, state)))
}

/// How many open types of a type have to be said, because nothing stands for them otherwise.
pub(super) fn said(inner: &Json) -> usize {
    let params = inner.get("generics").get("params").items().iter();
    let is_said = |one: &&Json| {
        let (kind, _) = one.get("kind").only();
        kind == "const" || kind == "type" && required(one)
    };
    params.filter(is_said).count()
}

/// An item of a list, which has to be the same in the language and in Rust.
fn plain(item: Shape) -> Result<Shape, String> {
    match item {
        Shape::Bool | Shape::Float | Shape::OwnText | Shape::OwnBytes => Ok(item),
        Shape::Type(..) | Shape::Open(_) => Ok(item),
        Shape::Int(name) if name == "i64" => Ok(Shape::Int(name)),
        _ => Err("a list of something that the language keeps in another way".to_owned()),
    }
}
