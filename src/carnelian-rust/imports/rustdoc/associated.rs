//! Associated types declared by an implementation and required by a bound.

use std::collections::BTreeMap;

use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Equality, Impl, Json, Open, Shape};

/// The scope of an implementation and its bounds on associated types.
pub(super) fn implementation(doc: Doc, generics: &Json) -> Option<(Scope, Vec<Open>)> {
    let mut scope = Scope::default();
    let predicates = generics.get("where_predicates").items();
    let direct = |rule: &Json| {
        let bound = rule.get("bound_predicate");
        *bound == Json::Null || !bound.get("type").get("generic").text().is_empty()
    };
    if predicates.iter().all(direct) {
        scope.read(doc, generics).ok()?;
        return Some((scope, Vec::new()));
    }

    let Json::Object(mut plain) = generics.clone() else { return None };
    let Json::List(rules) = plain.get_mut("where_predicates")? else { return None };
    rules.retain(direct);
    scope.read(doc, &Json::Object(plain)).ok()?;

    let mut extra = Vec::new();
    for rule in predicates.iter().filter(|rule| !direct(rule)) {
        let bound = rule.get("bound_predicate");
        let ty = bound.get("type");
        let bounds = bound.get("bounds").items();
        if !bounds.iter().all(plain_trait) {
            return None;
        }
        if ty.only().0 == "resolved_path" && *ty.get("resolved_path").get("args") == Json::Null {
            continue;
        }

        let path = ty.get("qualified_path");
        let part = projection(doc, path, &mut scope, extra.len())?;
        let refs = bounds.iter().collect::<Vec<_>>();
        let (traits, equalities) = super::open::traits(doc, &refs, &scope).ok()?;
        extra.push(Open { name: part, traits, equalities });
    }
    Some((scope, extra))
}

/// A trait whose arguments do not introduce further type or lifetime requirements.
fn plain_trait(bound: &Json) -> bool {
    let one = bound.get("trait_bound");
    one.get("modifier").text() == "none"
        && one.get("generic_params").items().is_empty()
        && *one.get("trait").get("args") == Json::Null
}

/// Binds a fresh name to the associated type in `<T as Trait>::Part: Bound`.
fn projection(doc: Doc, path: &Json, scope: &mut Scope, at: usize) -> Option<String> {
    let of = path.get("trait");
    if *of.get("args") != Json::Null || *path.get("args") != Json::Null {
        return None;
    }
    let name = path.get("name").text();
    let id = of.get("id");
    let owner = declares(doc, id, name).or_else(|| doc.path(id))?;

    let target = path.get("self_type").get("generic").text();
    let param = scope.open.iter_mut().find(|one| one.name == target)?;
    let key = format!("@{at}");
    let shape = Shape::Open(key.clone());
    param.equalities.push(Equality { owner, name: name.to_owned(), shape });
    Some(key)
}

/// An implementation for every `T` satisfying its bounds, rather than the example Rust lists it on.
pub(super) fn blanket(doc: Doc, one: &Json, of: String) -> Option<Impl> {
    let Json::Text(name) = one.get("blanket_impl").get("generic") else { return None };
    let generics = one.get("generics");
    let [formal] = generics.get("params").items() else { return None };
    if formal.get("name").text() != name || *one.get("trait").get("args") != Json::Null {
        return None;
    }

    let target = Shape::Open(name.clone());
    let mut scope = Scope::default();
    scope.name(name, target.clone());
    scope.me = Some(target.clone());
    scope.read(doc, generics).ok()?;
    let [bound] = scope.open.as_mut_slice() else { return None };
    let predicates = generics.get("where_predicates").items();
    let inline = formal.get("kind").get("type").get("bounds").items();
    let other = predicates.iter().flat_map(|p| p.get("bound_predicate").get("bounds").items());
    if other.chain(inline).any(|b| b.get("outlives").text() == "'static") {
        bound.traits.push("'static".to_owned());
    }

    let associated = definitions(doc, one, &scope, &of);
    Some(Impl { of, target, open: scope.open, item: None, associated })
}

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
