//! The public fields and variants that a program can construct or match.

use std::collections::BTreeMap;

use crate::imports::rustdoc::aliases::{resolved, types_of};
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Data, Json, RustType, Shape, Signature};

/// Borrowed text and byte fields readable independently of the tuple constructor.
pub(super) fn tuple_views(doc: Doc, of: &mut RustType, inner: &Json) {
    if of.lifetimes == 0 || !of.open.is_empty() {
        return;
    }
    let fields = inner.get("kind").get("tuple").items().iter().enumerate();
    for (at, id) in fields {
        let Some((doc, item)) = doc.item(id).filter(|(_, i)| doc.shows(i)) else { continue };
        let ty = item.get("inner").get("struct_field");
        if let Ok(one @ (Shape::Text | Shape::Bytes)) = shape(doc, ty, &Scope::default()) {
            of.fields.insert(at.to_string(), one);
        }
    }
}

/// The constructor of a public tuple struct whose fields can be held as they are.
pub(super) fn tuple(doc: Doc, of: &RustType, inner: &Json) -> Option<Box<Signature>> {
    let Json::List(ids) = inner.get("kind").get("tuple") else { return None };
    let mut scope = Scope::default();
    scope.read(doc, inner.get("generics")).ok()?;
    if of.lifetimes != 0 || of.open.len() != scope.open.len() {
        return None;
    }

    let mut params = Vec::new();
    for (at, id) in ids.iter().enumerate() {
        let (doc, item) = doc.item(id)?;
        if item.get("visibility").text() != "public" || !doc.shows(item) {
            return None;
        }
        let ty = shape(doc, item.get("inner").get("struct_field"), &scope).ok()?;
        let unsupported =
            |s: &Shape| s.converted() || matches!(s, Shape::TypeRef(..) | Shape::TypeMut(..));
        if !matches!(&ty, Shape::Int(size) if size == "usize") && ty.has(&unsupported) {
            return None;
        }
        params.push((at.to_string(), ty));
    }

    let args = of.open.iter().cloned().map(Shape::Open).collect();
    Some(Box::new(Signature {
        receiver: None,
        is_async: false,
        must_use: None,
        exits: false,
        open: scope.open,
        generics: of.open.clone(),
        params,
        gives: Shape::Type(of.path.clone(), args),
        raises: None,
        error_args: Vec::new(),
        lends: Vec::new(),
        lends_itself: false,
    }))
}

/// The fields of a struct or the individually usable variants of an enum.
pub fn data(
    doc: Doc,
    kind: &str,
    inner: &Json,
    unavailable: &mut BTreeMap<String, String>,
) -> Option<Data> {
    let params = inner.get("generics").get("params").items();
    if kind == "struct" && !doc.is_own()
        || params.iter().any(|p| kind != "enum" || p.get("kind").only().0 != "lifetime")
    {
        return None;
    }
    if kind == "struct" {
        let fields = inner.get("kind").get("plain").get("fields").items();
        let fields = fields.iter().map(|id| field(doc, id, true)).collect::<Option<Vec<_>>>()?;
        return (!fields.is_empty()).then_some(Data::Fields(fields));
    }

    let mut variants = Vec::new();
    for id in inner.get("variants").items() {
        let (_, item) = doc.item(id)?;
        let name = item.get("name").text().to_owned();
        match variant(doc, item) {
            Ok(parts) => variants.push((name, parts)),
            Err(_) if doc.is_own() => return None,
            Err(why) => drop(unavailable.insert(name, why.to_owned())),
        }
    }
    Some(Data::Variants(variants))
}

/// The fields that a variant exposes, or what keeps it from being used.
fn variant(doc: Doc, item: &Json) -> Result<Vec<(String, Shape)>, &'static str> {
    if !doc.is_own() && super::docs::is_unstable(item) {
        return Err("Rust marks it unstable");
    }
    if !doc.is_own() && item.get("attrs").items().iter().any(|a| a.text() == "non_exhaustive") {
        return Err("Rust marks this variant non-exhaustive");
    }

    let kind = item.get("inner").get("variant").get("kind");
    let ids = match kind.only() {
        ("tuple", ids) => ids.items(),
        ("struct", one) => one.get("fields").items(),
        _ => &[],
    };
    ids.iter()
        .map(|id| field(doc, id, false).ok_or("it holds a field that Carnelian cannot represent"))
        .collect()
}

/// A field with its name, which is a number in a tuple. Those of a variant are as open as the enum.
fn field(doc: Doc, id: &Json, may_be_private: bool) -> Option<(String, Shape)> {
    let (_, item) = doc.item(id)?;
    if may_be_private && !doc.shows(item) {
        return None;
    }
    let ty = item.get("inner").get("struct_field");
    Some((item.get("name").text().to_owned(), held(doc, ty)?))
}

/// The type of a field. A list in it is held as it is, whatever its items are.
fn held(doc: Doc, ty: &Json) -> Option<Shape> {
    let ty = resolved(doc, ty);
    let tuple = ty.get("tuple").items();
    if !tuple.is_empty() {
        return Some(Shape::Tuple(tuple.iter().map(|one| held(doc, one)).collect::<Option<_>>()?));
    }

    let path = ty.get("resolved_path");
    let name = path.get("path").text().rsplit("::").next().unwrap_or_default();
    match (name, types_of(path).as_slice()) {
        ("Vec", [item]) if item.get("primitive").text() != "u8" => {
            Some(Shape::List(Box::new(held(doc, item)?)))
        }
        ("Option", [inner]) => Some(Shape::Maybe(Box::new(held(doc, inner)?))),
        _ => shape(doc, &ty, &Scope::default()).ok(),
    }
}
