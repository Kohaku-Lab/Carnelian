//! The public fields and variants that a program can construct or match.

use crate::imports::rustdoc::aliases::{resolved, types_of};
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Data, Json, Shape};

/// The fields of a struct or the variants of an enum. Nothing when a part of it is private, or has no words in the
/// language.
pub fn data(doc: Doc, kind: &str, inner: &Json) -> Option<Data> {
    if kind == "struct" && !doc.is_own() || !inner.get("generics").get("params").items().is_empty()
    {
        return None;
    }
    if kind == "struct" {
        let fields = inner.get("kind").get("plain").get("fields").items();
        let fields = fields.iter().map(|id| field(doc, id, true)).collect::<Option<Vec<_>>>()?;
        return (!fields.is_empty()).then_some(Data::Fields(fields));
    }

    let variants = inner.get("variants").items().iter().map(|id| {
        let (_, item) = doc.item(id)?;
        if !doc.is_own()
            && (super::docs::is_unstable(item)
                || item.get("attrs").items().iter().any(|a| a.text() == "non_exhaustive"))
        {
            return None;
        }

        let kind = item.get("inner").get("variant").get("kind");
        let ids = match kind.only() {
            ("tuple", ids) => ids.items(),
            ("struct", one) => one.get("fields").items(),
            _ => &[],
        };
        let parts = ids.iter().map(|id| field(doc, id, false)).collect::<Option<Vec<_>>>()?;
        Some((item.get("name").text().to_owned(), parts))
    });
    variants.collect::<Option<Vec<_>>>().map(Data::Variants)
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
