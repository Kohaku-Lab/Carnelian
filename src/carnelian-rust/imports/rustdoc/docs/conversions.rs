//! Conversion bounds on the inputs of a Rust function.

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::{Json, Shape};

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
