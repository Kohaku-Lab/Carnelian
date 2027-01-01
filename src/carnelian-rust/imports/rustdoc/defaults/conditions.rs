//! Conditions of a trait implementation on a borrowed owner or an arithmetic value.

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::associated::read;
use crate::imports::rustdoc::docs::{projected, Doc};
use crate::imports::rustdoc::open::{asked, Scope};
use crate::imports::{Impl, Json, Shape};

/// Only a declared Self default makes an explicit Self argument interchangeable with omission.
pub(in crate::imports::rustdoc) fn ordinary_trait(doc: Doc, one: &Json, path: &str) -> bool {
    let of = one.get("trait");
    let arguments = of.get("args").get("angle_bracketed").get("args").items();
    for arg in arguments {
        match arg.only() {
            ("type", _) => {}
            ("lifetime", Json::Text(name)) if independent(one, name) => {}
            _ => return false,
        }
    }

    let args = types_of(of);
    if args.is_empty() {
        return true;
    }
    let [arg] = args.as_slice() else { return false };
    if **arg != *one.get("for") && arg.get("generic").text() != "Self" {
        return false;
    }

    if matches!(path, "std::cmp::PartialEq" | "std::cmp::PartialOrd") {
        return true;
    }
    let Some((_, item)) = doc.item(of.get("id")) else { return false };
    let params = item.get("inner").get("trait").get("generics").get("params").items();
    let [param] = params else { return false };
    param.get("kind").get("type").get("default").get("generic").text() == "Self"
}

/// A lifetime that the implementation accepts for any input, independent of the receiver.
pub(super) fn independent(one: &Json, name: &str) -> bool {
    let rules = one.get("generics");
    let declared = rules.get("params").items().iter().any(|param| {
        let life = param.get("kind").get("lifetime");
        param.get("name").text() == name
            && matches!(life.get("outlives"), Json::List(xs) if xs.is_empty())
    });

    declared
        && occurrences(rules, name) == 1
        && occurrences(one.get("trait"), name) == 1
        && occurrences(one.get("for"), name) == 0
}

/// The number of mentions of a lifetime in a rustdoc type or bound.
fn occurrences(value: &Json, name: &str) -> usize {
    match value {
        Json::Text(word) => usize::from(word == name),
        Json::Object(fields) => fields.values().map(|v| occurrences(v, name)).sum(),
        Json::List(items) => items.iter().map(|v| occurrences(v, name)).sum(),
        _ => 0,
    }
}

/// A shared implementation usable for an arbitrary local borrow, not a particular lifetime.
fn unrestricted(doc: Doc, target: &Json, rules: &Json) -> bool {
    if super::lifetimes::needs_static(doc, target)
        || rules.get("where_predicates").items().iter().any(|p| p.only().0 == "lifetime_predicate")
    {
        return false;
    }

    let mut declared =
        rules.get("params").items().iter().filter(|p| p.get("kind").only().0 == "lifetime");
    declared.all(|p| p.get("kind").get("lifetime").get("outlives").items().is_empty())
}

/// A borrow of the owner cannot last longer than the owner's stored values.
pub(in crate::imports::rustdoc) fn read_impl(doc: Doc, one: &Json, path: &str) -> Option<Scope> {
    let mut scope = Scope::default();
    let rules = one.get("generics");
    let borrow = one.get("for").get("borrowed_ref");
    if !unrestricted(doc, one.get("for"), rules) {
        return None;
    }
    if read(&mut scope, doc, rules).is_ok() {
        return Some(scope);
    }
    if let Some(valid) = projected(doc, one, path) {
        return Some(valid);
    }

    let Json::Text(life) = borrow.get("lifetime") else { return None };
    if borrow.get("is_mutable").is_true() {
        return None;
    }
    let stored = types_of(borrow.get("type").get("resolved_path"));
    let mut revised = rules.clone();
    let Json::Object(fields) = &mut revised else { return None };
    let Json::List(params) = fields.get_mut("params")? else { return None };
    let mut changed = false;

    for param in params {
        let Json::Object(param) = param else { return None };
        if !stored.iter().any(|arg| Some(arg.get("generic")) == param.get("name")) {
            continue;
        }
        let Json::Object(kind) = param.get_mut("kind")? else { return None };
        let Json::Object(details) = kind.get_mut("type")? else { return None };
        let Json::List(bounds) = details.get_mut("bounds")? else { return None };
        for bound in bounds {
            if bound.get("outlives").text() == life {
                let Json::Object(fields) = bound else { return None };
                fields.insert("outlives".into(), Json::Text("'static".into()));
                changed = true;
            }
        }
    }

    if !changed {
        return None;
    }
    let mut scope = Scope::default();
    read(&mut scope, doc, &revised).ok()?;
    Some(scope)
}

/// A shared iterator implemented by forwarding the same unrestricted input borrow.
pub(in crate::imports::rustdoc) fn same_borrow(doc: Doc, one: &Json, rule: &Json) -> bool {
    let rules = one.get("generics");
    let [life, item] = rules.get("params").items() else { return false };
    let name = life.get("name");
    let args = one.get("trait").get("args").get("angle_bracketed");
    let [arg] = args.get("args").items() else { return false };
    if arg.get("lifetime") != name
        || name.text().is_empty()
        || name.text() == "'static"
        || life.get("kind").only().0 != "lifetime"
        || !unrestricted(doc, one.get("for"), rules)
    {
        return false;
    }

    let borrow = rule.get("type").get("borrowed_ref");
    if borrow.get("lifetime") != name
        || !rule.get("generic_params").items().is_empty()
        || item.get("name") != one.get("for").get("generic")
    {
        return false;
    }
    let [of] = rule.get("bounds").items() else { return false };
    let bound = of.get("trait_bound");
    let source = bound.get("trait");
    if bound.get("modifier").text() != "none"
        || !bound.get("generic_params").items().is_empty()
        || *source.get("args") != Json::Null
        || doc.path(source.get("id")).as_deref() != Some("rayon::iter::IntoParallelIterator")
    {
        return false;
    }

    let kind = item.get("kind").get("type");
    let [lasting, maybe] = kind.get("bounds").items() else { return false };
    let sized = maybe.get("trait_bound");
    lasting.get("outlives") == name
        && sized.get("modifier").text() == "maybe"
        && doc.path(sized.get("trait").get("id")).as_deref() == Some("std::marker::Sized")
}

/// Numeric witnesses for a blanket implementation with a closed arithmetic operation.
pub(in crate::imports::rustdoc) fn arithmetic(doc: Doc, one: &Json) -> Vec<Impl> {
    let Some(of) = arithmetic_trait(doc, one) else { return vec![] };
    [Shape::Int("i64".into()), Shape::Float]
        .into_iter()
        .map(|target| Impl {
            of: of.clone(),
            target,
            open: vec![],
            item: None,
            associated: Default::default(),
        })
        .collect()
}

/// A single parameter constrained exclusively by requirements shared by i64 and f64.
fn arithmetic_trait(doc: Doc, one: &Json) -> Option<String> {
    let Json::Text(name) = one.get("for").get("generic") else { return None };
    let contract = one.get("trait");
    if *contract.get("args") != Json::Null
        || one.get("is_negative").is_true()
        || !one.get("items").items().is_empty()
        || *one.get("blanket_impl") != Json::Null
    {
        return None;
    }

    let rules = one.get("generics");
    let [formal] = rules.get("params").items() else { return None };
    if formal.get("name").text() != name || formal.get("kind").only().0 != "type" {
        return None;
    }

    for rule in rules.get("where_predicates").items() {
        let predicate = rule.get("bound_predicate");
        if predicate.get("type").get("generic").text() != name
            || !predicate.get("generic_params").items().is_empty()
        {
            return None;
        }
    }

    let asked = asked(rules).ok()?;
    let [(_, bounds)] = asked.as_slice() else { return None };
    let mut operation = false;
    for bound in bounds {
        operation |= numeric_bound(doc, bound, name)?;
    }
    operation.then(|| doc.path(contract.get("id")))?
}

/// Whether a proved numeric bound specifies the arithmetic operation itself.
fn numeric_bound(doc: Doc, bound: &Json, name: &str) -> Option<bool> {
    let bound = bound.get("trait_bound");
    if bound.get("modifier").text() != "none" || !bound.get("generic_params").items().is_empty() {
        return None;
    }
    let of = bound.get("trait");
    let path = doc.path(of.get("id"))?;

    if *of.get("args") == Json::Null {
        return matches!(
            path.as_str(),
            "std::clone::Clone"
                | "std::marker::Copy"
                | "std::fmt::Debug"
                | "std::cmp::PartialOrd"
                | "std::cmp::PartialEq"
                | "std::default::Default"
        )
        .then_some(false);
    }

    if !Impl::binary(&path) {
        return None;
    }
    let args = of.get("args").get("angle_bracketed");
    let [rhs] = args.get("args").items() else { return None };
    let [output] = args.get("constraints").items() else { return None };
    let same = output.get("binding").get("equality").get("type").get("generic");
    (rhs.get("type").get("generic").text() == name
        && output.get("name").text() == "Output"
        && same.text() == name
        && *output.get("args") == Json::Null)
        .then_some(true)
}
