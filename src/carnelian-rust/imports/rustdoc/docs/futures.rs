//! The result of awaiting a Rust call.

use std::collections::HashMap;

use crate::imports::rustdoc::aliases::{replaced, types_of};
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Json, Shape};

/// Whether a call must be awaited, and what it gives then.
pub fn awaited(doc: Doc, function: &Json, scope: &mut Scope) -> (bool, Json) {
    let output = function.get("sig").get("output");
    if function.get("header").get("is_async").is_true() {
        return (true, output.clone());
    }

    let bounds = output.get("impl_trait").items();
    for bound in bounds {
        let of = bound.get("trait_bound").get("trait");
        if is_future(doc, of) {
            let args = of.get("args").get("angle_bracketed");
            for one in args.get("constraints").items() {
                if one.get("name").text() == "Output" {
                    return (true, one.get("binding").get("equality").get("type").clone());
                }
            }
        }
    }

    match named(doc, output.get("resolved_path"), scope) {
        Some(ty) => (true, ty),
        None => (false, output.clone()),
    }
}

/// Only the standard Future trait, not a namesake or IntoFuture.
fn is_future(doc: Doc, of: &Json) -> bool {
    matches!(
        doc.path(of.get("id")).as_deref(),
        Some("core::future::future::Future" | "core::future::Future" | "std::future::Future")
    )
}

/// The associated output of a future, including a private adapter returned by a method.
fn named(doc: Doc, path: &Json, scope: &mut Scope) -> Option<Json> {
    let id = path.get("id");
    let (here, item) = doc.item(id)?;
    let public = doc.written_at(id).is_some_and(|key| doc.docs.known_as.contains_key(&key));
    if here.at != doc.at || public && *path.get("args") != Json::Null {
        return None;
    }

    let ids = item.get("inner").only().1.get("impls").items();
    for (doc, item) in ids.iter().filter_map(|id| doc.item(id)) {
        let one = item.get("inner").get("impl");
        if !is_future(doc, one.get("trait")) || *one.get("blanket_impl") != Json::Null {
            continue;
        }

        let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
        let (_, output) =
            items.into_iter().find(|(_, item)| item.get("name").text() == "Output")?;
        let out = output.get("inner").get("assoc_type").get("type");
        let names = substitutions(one, path)?;
        requirements(doc, one, &names, scope)?;
        return Some(replaced(out, &names));
    }
    None
}

/// Carries the future's bounds onto the function's corresponding type parameters.
fn requirements(
    doc: Doc,
    one: &Json,
    names: &HashMap<String, Json>,
    scope: &mut Scope,
) -> Option<()> {
    let mut required = Scope::default();
    for (formal, actual) in names {
        let ty = shape(doc, actual, scope).ok()?;
        if !matches!(ty, Shape::Open(_)) {
            return None;
        }
        required.name(formal, ty);
    }
    required.read(doc, one.get("generics")).ok()?;

    for bound in required.open {
        if let Some(current) = scope.open.iter_mut().find(|p| p.name == bound.name) {
            current.traits.extend(bound.traits);
            current.equalities.extend(bound.equalities);
        } else {
            scope.open.push(bound);
        }
    }
    Some(())
}

/// Type arguments of an implementation such as `Future for WriteAll<'_, W>`.
fn substitutions(one: &Json, path: &Json) -> Option<HashMap<String, Json>> {
    let formal = types_of(one.get("for").get("resolved_path"));
    let given = types_of(path);
    if formal.len() != given.len() {
        return None;
    }

    let mut names = HashMap::new();
    for (arg, value) in formal.into_iter().zip(given) {
        let Json::Text(key) = arg.get("generic") else { return None };
        if names.insert(key.clone(), value.clone()).is_some() {
            return None;
        }
    }
    Some(names)
}
