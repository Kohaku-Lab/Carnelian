//! Associated types supplied by one concrete input of a Rust function.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use crate::imports::rustdoc::associated::read;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::{Equality, Json, Shape};

/// Concrete associated types and explicit `type Id = <T as Trait>::Id` on `&T`.
pub(in crate::imports::rustdoc) fn definitions(
    doc: Doc,
    one: &Json,
    scope: &Scope,
    path: &str,
) -> BTreeMap<String, Shape> {
    let mut values = crate::imports::rustdoc::associated::definitions(doc, one, scope, path);
    if path == "std::ops::Index" {
        if let Some(output) = indexed_slice(doc, one) {
            values.insert("Output".into(), output);
        }
    }
    let Some(Shape::OpenRef(name)) = &scope.me else { return values };
    let Some(bound) = scope.open.iter().find(|p| p.name == *name) else { return values };
    if !bound.traits.iter().any(|p| p == path) {
        return values;
    }

    for (doc, item) in one.get("items").items().iter().filter_map(|id| doc.item(id)) {
        let ty = item.get("inner").get("assoc_type");
        let projected = ty.get("type").get("qualified_path");
        let owner = projected.get("trait");
        if projected.get("name") == item.get("name")
            && projected.get("self_type").get("generic").text() == name
            && doc.path(owner.get("id")).as_deref() == Some(path)
            && *owner.get("args") == Json::Null
            && *projected.get("args") == Json::Null
            && ty.get("generics").get("params").items().is_empty()
        {
            values.insert(item.get("name").text().to_owned(), Shape::Open("@delegate".into()));
        }
    }
    values
}

/// Unsized output of `Index`: an indexed string or byte slice is always borrowed.
fn indexed_slice(doc: Doc, one: &Json) -> Option<Shape> {
    let mut items = one.get("items").items().iter().filter_map(|id| doc.item(id));
    let (_, output) = items.find(|(_, item)| item.get("name").text() == "Output")?;
    let ty = output.get("inner").get("assoc_type").get("type");
    if ty.get("primitive").text() == "str" {
        return Some(Shape::Text);
    }
    (ty.get("slice").get("primitive").text() == "u8").then_some(Shape::Bytes)
}

/// A checked signature or a signature with repeated projections of its first argument named once.
pub(in crate::imports::rustdoc) fn prepare<'a>(
    doc: Doc,
    inner: &'a Json,
    scope: &mut Scope,
    free: bool,
) -> Result<Cow<'a, Json>, String> {
    if super::lifetimes::requires_static(inner.get("generics")) {
        return Err("it requires a borrow that lasts for the whole program".to_owned());
    }
    let why = match read(scope, doc, inner.get("generics")) {
        Ok(()) => return Ok(Cow::Borrowed(inner)),
        Err(why) if free => why,
        Err(why) => return Err(why),
    };
    let first = inner.get("sig").get("inputs").items().first().ok_or_else(|| why.clone())?;
    let [_, ty] = first.items() else { return Err(why) };
    let key = ty.get("generic").text();
    if key.is_empty() || !has_projection(inner.get("generics"), key) {
        return Err(why);
    }

    let mut revised = inner.clone();
    let mut equations = Vec::new();
    if replace(doc, &mut revised, key, &mut equations).is_none() || equations.is_empty() {
        return Err(why);
    }
    *scope = Scope::default();
    for eq in &equations {
        let Shape::Open(slot) = &eq.shape else { return Err(why) };
        scope.name(slot, eq.shape.clone());
    }

    read(scope, doc, revised.get("generics"))?;
    let owner = scope.open.iter_mut().find(|p| p.name == key).ok_or(why)?;
    owner.equalities.extend(equations);
    Ok(Cow::Owned(revised))
}

/// A generic argument mentioned as the owner of an associated type in a bound.
fn has_projection(value: &Json, key: &str) -> bool {
    match value {
        Json::List(items) => items.iter().any(|part| has_projection(part, key)),
        Json::Object(items) => {
            items
                .get("qualified_path")
                .is_some_and(|q| q.get("self_type").get("generic").text() == key)
                || items.values().any(|v| has_projection(v, key))
        }
        _ => false,
    }
}

/// Replace only direct projections of this parameter, retaining their defining trait paths.
fn replace(doc: Doc, value: &mut Json, key: &str, equations: &mut Vec<Equality>) -> Option<()> {
    let part = value.get("qualified_path");
    if *part == Json::Null {
        match value {
            Json::List(entries) => {
                for item in entries {
                    replace(doc, item, key, equations)?;
                }
            }

            Json::Object(entries) => {
                for item in entries.values_mut() {
                    replace(doc, item, key, equations)?;
                }
            }
            _ => {}
        }
        return Some(());
    }

    let of = part.get("trait");
    if part.get("self_type").get("generic").text() != key
        || *part.get("args") != Json::Null
        || *of.get("args") != Json::Null
    {
        return None;
    }

    let owner = doc.path(of.get("id"))?;
    let name = part.get("name").text().to_owned();
    let slot = format!("@project:{owner}::{name}");
    let eq = Equality { owner, name, shape: Shape::Open(slot.clone()) };
    if !equations.contains(&eq) {
        equations.push(eq);
    }
    *value = Json::Object(HashMap::from([("generic".into(), Json::Text(slot))]));
    Some(())
}
