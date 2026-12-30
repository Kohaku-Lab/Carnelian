//! Associated types declared by an implementation and required by a bound.

use std::collections::BTreeMap;

use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Equality, Json, Shape};

/// The half-open Rust range accepted by a range bound.
pub(super) fn range(
    doc: Doc,
    of: &Json,
    item: &Json,
    scope: &Scope,
) -> Result<Option<Shape>, String> {
    let path = doc.path(of.get("id"));
    if !matches!(
        path.as_deref(),
        Some("std::ops::RangeBounds" | "rand::distr::uniform::SampleRange")
    ) {
        return Ok(None);
    }
    let item = shape(doc, item, scope)?;
    Ok(Some(Shape::Type("std::ops::Range".to_owned(), vec![item])))
}

/// The type equalities on one bound, as in `Data<Elem = A>`.
pub fn constraints(doc: Doc, of: &Json, scope: &Scope) -> Result<Vec<Equality>, String> {
    let args = of.get("args").get("angle_bracketed");
    args.get("constraints")
        .items()
        .iter()
        .map(|one| {
            let ty = one.get("binding").get("equality").get("type");
            if *ty == Json::Null || *one.get("args") != Json::Null {
                return Err("it needs a bound on an associated type".to_owned());
            }

            let name = one.get("name").text();
            let id = of.get("id");
            let owner = declares(doc, id, name).or_else(|| doc.path(id));
            let owner = owner.ok_or("it names a trait outside the crate")?;
            Ok(Equality { owner, name: name.to_owned(), shape: shape(doc, ty, scope)? })
        })
        .collect()
}

/// The trait declaring `name`, which may be a parent of the one in the bound.
fn declares(doc: Doc, id: &Json, name: &str) -> Option<String> {
    let path = doc.path(id)?;
    let (doc, item) = doc.item(id)?;
    let contract = item.get("inner").get("trait");
    for id in contract.get("items").items() {
        if let Some((_, item)) = doc.item(id) {
            if item.get("name").text() == name && item.get("inner").only().0 == "assoc_type" {
                return Some(path);
            }
        }
    }

    let mut parents = contract.get("bounds").items().iter();
    parents.find_map(|one| declares(doc, one.get("trait_bound").get("trait").get("id"), name))
}

/// The names an implementation defines for its associated types.
pub fn definitions(doc: Doc, one: &Json, scope: &Scope, path: &str) -> BTreeMap<String, Shape> {
    let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
    items
        .filter_map(|(doc, item)| {
            let (kind, part) = item.get("inner").only();
            let name = item.get("name").text();
            if kind != "assoc_type" || !part.get("generics").get("params").items().is_empty() {
                return None;
            }

            if matches!(
                (path, name),
                ("std::iter::Iterator" | "std::iter::IntoIterator", "Item")
                    | ("std::ops::Deref", "Target")
            ) {
                return None;
            }
            let ty = shape(doc, part.get("type"), scope).ok()?;
            Some((name.to_owned(), ty))
        })
        .collect()
}
