//! Conversion bounds on the inputs of a Rust function.

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::{asked, Scope};
use crate::imports::{Json, Open, Shape};

/// The public bound that supplies a private trait through `impl<T: Bound> Trait for T`.
fn supplied_by(doc: Doc, id: &Json) -> Option<String> {
    let path = doc.written_at(id)?;
    if doc.docs.known_as.contains_key(&path) || !path.contains("::") {
        return None;
    }

    let (doc, item) = doc.item(id)?;
    let contract = item.get("inner").get("trait");
    let [id] = contract.get("implementations").items() else { return None };
    let (doc, item) = doc.item(id)?;
    let rule = item.get("inner").get("impl");
    let generics = rule.get("generics");
    let [param] = generics.get("params").items() else { return None };

    if rule.get("is_negative").is_true()
        || rule.get("for").get("generic") != param.get("name")
        || !generics.get("where_predicates").items().is_empty()
        || *rule.get("trait").get("args") != Json::Null
    {
        return None;
    }

    let [bound] = param.get("kind").get("type").get("bounds").items() else { return None };
    let of = bound.get("trait_bound").get("trait");
    if *of.get("args") != Json::Null {
        return None;
    }
    doc.path(of.get("id"))
}

/// A named trait, or the bound that makes a private conversion trait available.
pub fn requirement(doc: Doc, of: &Json) -> Option<String> {
    let id = of.get("id");
    if *of.get("args") == Json::Null {
        if let Some(path) = supplied_by(doc, id) {
            return Some(path);
        }
    }
    doc.path(id)
}

/// `Target: TryFrom<K>` and the optional requirement that its error converts to another type.
pub fn from_text(doc: Doc, predicate: &Json, scope: &mut Scope) -> Option<()> {
    let [bound] = predicate.get("bounds").items() else { return None };
    let of = bound.get("trait_bound").get("trait");
    let ty = predicate.get("type");
    let part = ty.get("qualified_path");

    let (target, conversion, error) = match doc.written_at(of.get("id"))?.as_str() {
        "core::convert::TryFrom" => (ty, of, None),
        "core::convert::Into" if part.get("name").text() == "Error" => {
            let dest = *types_of(of).first()?;
            (part.get("self_type"), part.get("trait"), Some(dest))
        }
        _ => return None,
    };

    if doc.written_at(conversion.get("id"))? != "core::convert::TryFrom" {
        return None;
    }
    let name = types_of(conversion).first()?.get("generic").text();
    let source = scope.meaning(name).ok()?;
    let empty =
        |p: &crate::imports::Open| p.name == name && p.traits.is_empty() && p.equalities.is_empty();
    if source != Shape::Text && !scope.open.iter().any(empty) {
        return None;
    }

    let (here, rule) = implementation(doc, target, "core::convert::TryFrom", |_, arg| {
        let reference = arg.get("borrowed_ref");
        reference.get("type").get("primitive").text() == "str"
            && !reference.get("is_mutable").is_true()
            && *reference.get("lifetime") == Json::Null
    })?;

    if let Some(dest) = error {
        let mut members = rule.get("items").items().iter().filter_map(|id| here.item(id));
        let (part, item) = members.find(|(_, item)| item.get("name").text() == "Error")?;
        let ty = item.get("inner").get("assoc_type").get("type");
        let source = part.written_at(ty.get("resolved_path").get("id"))?;
        implementation(doc, dest, "core::convert::From", |doc, arg| {
            doc.written_at(arg.get("resolved_path").get("id")).as_ref() == Some(&source)
        })?;
    }
    scope.open.retain(|one| one.name != name);
    scope.name(name, Shape::Text);
    Some(())
}

/// Single-use conversion parameters whose target also accepts string dictionaries.
pub fn map_input(doc: Doc, inner: &Json, inputs: &[&[Json]], scope: &mut Scope) {
    let Ok(all) = asked(inner.get("generics")) else { return };
    for (name, bounds) in all {
        let [bound] = bounds.as_slice() else { continue };
        if !matches!(scope.meaning(&name), Ok(Shape::Type(_, _))) {
            continue;
        }
        let arg = bound.get("trait_bound").get("trait");
        let Some(target) = text_map(doc, arg) else { continue };

        if !inputs.iter().any(|one| one[1].get("generic").text() == name)
            || mentions(inner.get("sig"), &name) != 1
            || mentions(inner.get("generics"), &name) != 0
        {
            continue;
        }
        let traits = vec![format!("MapInto<{target}>")];
        scope.name(&name, Shape::Open(name.clone()));
        scope.open.push(Open { name, traits, equalities: vec![] });
    }
}

/// The number of occurrences of a generic type in a function signature.
fn mentions(ty: &Json, name: &str) -> usize {
    let here = usize::from(ty.get("generic").text() == name);
    let parts = ty.entries().map(|(_, value)| value).chain(ty.items());
    here + parts.map(|value| mentions(value, name)).sum::<usize>()
}

/// An owned map of string keys and values accepted as an alternative to the target itself.
fn text_map(doc: Doc, of: &Json) -> Option<String> {
    if doc.written_at(of.get("id"))? != "core::convert::Into" {
        return None;
    }
    let target = *types_of(of).first()?;
    let named = target.get("resolved_path");
    let name = doc.path(named.get("id"))?;
    let standard = |part: Doc, ty: &Json| {
        part.written_at(ty.get("resolved_path").get("id")).as_deref()
            == Some("alloc::string::String")
    };
    implementation(doc, target, "core::convert::From", standard)?;

    let (doc, item) = doc.item(named.get("id"))?;
    let ids = item.get("inner").only().1.get("impls").items();
    let mut rules = ids.iter().filter_map(|id| doc.item(id));
    let found = rules.any(|(doc, item)| {
        let rule = item.get("inner").get("impl");
        map_source(doc, rule, &name).is_some()
    });
    found.then_some(name)
}

/// A `From<BTreeMap<String, V>>` implementation for which `V = String` is valid.
fn map_source(doc: Doc, rule: &Json, target: &str) -> Option<()> {
    let of = rule.get("trait");
    if rule.get("is_negative").is_true() || doc.written_at(of.get("id"))? != "core::convert::From" {
        return None;
    }
    let map = types_of(of).first()?.get("resolved_path");
    if doc.written_at(map.get("id"))? != "alloc::collections::btree::map::BTreeMap" {
        return None;
    }

    let args = types_of(map);
    let [key, value] = args.as_slice() else { return None };
    let key = doc.written_at(key.get("resolved_path").get("id"))?;
    let name = value.get("generic").text();
    if key != "alloc::string::String" || name.is_empty() {
        return None;
    }

    let generics = rule.get("generics");
    let [param] = generics.get("params").items() else { return None };
    if param.get("name").text() != name {
        return None;
    }

    let mut bounds = vec![param.get("kind").get("type").get("bounds")];
    for predicate in generics.get("where_predicates").items() {
        let bound = predicate.get("bound_predicate");
        if bound.get("type").get("generic").text() != name {
            return None;
        }
        bounds.push(bound.get("bounds"));
    }
    bounds.into_iter().flat_map(Json::items).all(|b| string_bound(doc, b, target)).then_some(())
}

/// Requirements on an owned string, including its checked conversion to the target.
fn string_bound(doc: Doc, bound: &Json, target: &str) -> bool {
    if bound.get("outlives").text() == "'static" {
        return true;
    }

    let of = bound.get("trait_bound").get("trait");
    match doc.written_at(of.get("id")).as_deref() {
        Some(
            "core::marker::Send" | "core::marker::Sync" | "core::clone::Clone" | "core::fmt::Debug",
        ) => true,
        Some("core::convert::Into") => types_of(of).first().is_some_and(|ty| {
            let to = ty.get("resolved_path");
            doc.path(to.get("id")).as_deref() == Some(target) && *to.get("args") == Json::Null
        }),
        _ => false,
    }
}

/// A concrete, unconditional implementation of a conversion to the named type.
fn implementation<'a>(
    doc: Doc<'a>,
    target: &Json,
    path: &str,
    accepts: impl Fn(Doc, &Json) -> bool,
) -> Option<(Doc<'a>, &'a Json)> {
    let named = target.get("resolved_path");
    if *named.get("args") != Json::Null {
        return None;
    }
    let (doc, item) = doc.item(named.get("id"))?;
    let ids = item.get("inner").only().1.get("impls").items();
    let mut rules = ids.iter().filter_map(|id| doc.item(id));

    rules.find_map(|(doc, item)| {
        let rule = item.get("inner").get("impl");
        let of = rule.get("trait");
        if doc.written_at(of.get("id"))? != path || rule.get("is_negative").is_true() {
            return None;
        }

        let generics = rule.get("generics");
        if !generics.get("params").items().is_empty()
            || !generics.get("where_predicates").items().is_empty()
        {
            return None;
        }
        let arg = *types_of(of).first()?;
        accepts(doc, arg).then_some((doc, rule))
    })
}
