//! Associated types declared by an implementation and required by a bound.

use std::collections::BTreeMap;

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Equality, Impl, Json, Open, Shape};

/// Reads a function or impl's bounds, including requirements on projections of its parameters.
pub(super) fn read(scope: &mut Scope, doc: Doc, generics: &Json) -> Result<(), String> {
    let why = "it asks more of its types than the language can say";
    let predicates = generics.get("where_predicates").items();
    let direct = |rule: &Json| {
        let bound = rule.get("bound_predicate");
        *bound == Json::Null || !bound.get("type").get("generic").text().is_empty()
    };
    if predicates.iter().all(direct) {
        return scope.read(doc, generics);
    }

    let Json::Object(mut plain) = generics.clone() else { return Err(why.to_owned()) };
    let Some(Json::List(rules)) = plain.get_mut("where_predicates") else {
        return Err(why.to_owned());
    };
    rules.retain(direct);
    scope.read(doc, &Json::Object(plain))?;

    for rule in predicates.iter().filter(|rule| !direct(rule)) {
        let bound = rule.get("bound_predicate");
        let ty = bound.get("type");
        let bounds = bound.get("bounds").items();
        if text_key(doc, ty, bounds, scope) || super::docs::from_text(doc, bound, scope).is_some() {
            continue;
        }
        if !bounds.iter().all(plain_trait) {
            return Err(why.to_owned());
        }
        if ty.only().0 == "resolved_path" && *ty.get("resolved_path").get("args") == Json::Null {
            continue;
        }

        let path = ty.get("qualified_path");
        let name = projection(doc, path, scope, scope.open.len()).ok_or(why)?;
        let refs = bounds.iter().collect::<Vec<_>>();
        let (traits, equalities) = super::open::traits(doc, &refs, scope)?;
        scope.open.push(Open { name, traits, equalities });
    }
    Ok(())
}

/// A lookup by `&str` under `String: Borrow<Q>, Q: ?Sized + Eq + Ord + Hash`.
fn text_key(doc: Doc, ty: &Json, bounds: &[Json], scope: &mut Scope) -> bool {
    let [bound] = bounds else { return false };
    let of = bound.get("trait_bound").get("trait");
    if doc.written_at(ty.get("resolved_path").get("id")).as_deref() != Some("alloc::string::String")
        || doc.written_at(of.get("id")).as_deref() != Some("core::borrow::Borrow")
    {
        return false;
    }
    let Some(key) = types_of(of).first().map(|ty| ty.get("generic").text()) else { return false };
    let Some(param) = scope.open.iter().find(|p| p.name == key) else { return false };

    let allowed = ["std::cmp::Ord", "std::cmp::Eq", "std::hash::Hash", "?Sized"];
    let unsized_key = param.traits.iter().any(|t| t == "?Sized");
    if !unsized_key
        || !param.equalities.is_empty()
        || !param.traits.iter().all(|t| allowed.contains(&t.as_str()))
    {
        return false;
    }
    scope.open.retain(|p| p.name != key);
    scope.name(key, Shape::Text);
    true
}

/// `I: Iterator<Item = B>, B: Borrow<X>` is satisfied by an iterator of `X` itself.
pub(super) fn borrowed_item(
    doc: Doc,
    scope: &mut Scope,
    asked: &[(String, Vec<&Json>)],
    name: &str,
    ty: &Json,
) -> Result<(), String> {
    let why = "it requires `Borrow` of a specific type";
    let (_, bounds) = asked.iter().find(|(n, _)| n == name).ok_or(why)?;
    if bounds.len() != 1 || scope.meaning(name).is_ok() {
        return Err(why.to_owned());
    }

    let is_item = asked.iter().flat_map(|(_, bounds)| bounds).any(|bound| {
        let of = bound.get("trait_bound").get("trait");
        let args = of.get("args").get("angle_bracketed");
        args.get("constraints")
            .items()
            .iter()
            .any(|one| one.get("binding").get("equality").get("type").get("generic").text() == name)
    });
    let target = shape(doc, ty, scope)?;
    if !is_item || !matches!(&target, Shape::Type(_, args) if args.is_empty()) {
        return Err(why.to_owned());
    }
    scope.name(name, target);
    Ok(())
}

/// The right operand of a binary operator, defaulting to the left type.
pub(super) fn operand(doc: Doc, of: &Json, scope: &Scope) -> Option<Shape> {
    match types_of(of).as_slice() {
        [] => scope.me.clone(),
        [other] => shape(doc, other, scope).ok(),
        _ => None,
    }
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
    let Shape::Open(target) = scope.meaning(target).ok()? else { return None };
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

            if super::defaults::needs_static(doc, ty) {
                return Err("its associated type requires a borrow for the whole program".into());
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

/// The unsized bytes exposed by a dereference implementation.
pub fn deref_target(name: &str, ty: &Json) -> Option<Shape> {
    (name == "Target" && ty.get("slice").get("primitive").text() == "u8").then_some(Shape::Bytes)
}

/// A blanket iterator implementation forwarding its item and iterator from `&I`.
pub fn forwarded(doc: Doc, one: &Json, path: &str) -> Option<Impl> {
    let name = one.get("for").get("generic").text();
    if name.is_empty() || path != "rayon::iter::IntoParallelRefIterator" {
        return None;
    }
    let [rule] = one.get("generics").get("where_predicates").items() else { return None };
    let rule = rule.get("bound_predicate");
    let borrow = rule.get("type").get("borrowed_ref");
    if !super::defaults::same_borrow(doc, one, rule) {
        return None;
    }

    if borrow.get("is_mutable").is_true() || borrow.get("type").get("generic").text() != name {
        return None;
    }

    let [bound] = rule.get("bounds").items() else { return None };
    let id = bound.get("trait_bound").get("trait").get("id");
    let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
    let mut associated = BTreeMap::new();

    for (_, item) in items {
        let projection = item.get("inner").get("assoc_type").get("type").get("qualified_path");
        if projection.get("trait").get("id") == id
            && projection.get("self_type") == rule.get("type")
        {
            let source = projection.get("name").text();
            associated.insert(item.get("name").text().to_owned(), Shape::Open(source.into()));
        }
    }

    let param = Open { name: name.into(), traits: vec![doc.path(id)?], equalities: vec![] };
    Some(Impl {
        of: path.into(),
        target: Shape::OpenRef(name.into()),
        open: vec![param],
        item: None,
        associated,
    })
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
