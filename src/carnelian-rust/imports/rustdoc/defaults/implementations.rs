//! Default arguments chosen by the receiver of a trait implementation.

use crate::imports::rustdoc::aliases::{marker, types_of};
use crate::imports::rustdoc::defaults::conditions::independent;
use crate::imports::rustdoc::defaults::slots::positions;
use crate::imports::rustdoc::docs::{requirement, Doc};
use crate::imports::rustdoc::open::{asked, Scope};
use crate::imports::rustdoc::shapes::{said, shape};
use crate::imports::{Json, Shape};

/// The concrete subject of an implementation, and its own choices for associated items.
pub(in crate::imports::rustdoc) fn subject(
    doc: Doc,
    one: &Json,
    scope: &mut Scope,
) -> Option<Shape> {
    let target = one.get("for");
    let inner = match target.only() {
        ("borrowed_ref", reference) => reference.get("type"),
        _ => target,
    };
    let path = inner.get("resolved_path");
    if let Some((owner, item)) = doc.item(path.get("id")) {
        let def = item.get("inner").only().1;
        let args = types_of(path);

        let visible = said(def);
        if args.len() > visible {
            let slots = positions(def)?;
            let (before, hidden) = args.split_at(visible);
            let rules = one.get("generics");

            for (slot, arg) in slots[visible..].iter().zip(hidden) {
                let ("generic", name) = arg.only() else { continue };
                let default = slot.get("kind").get("type").get("default");
                let name = name.text();
                if before.iter().any(|ty| mentions(ty, name)) || scope.defines(name) {
                    return None;
                }

                if !matches!(scope.meaning(name), Ok(Shape::Open(ref key)) if key == name) {
                    marker(owner, default)?;
                    continue;
                }
                let value = if let ("generic", prior) = default.only() {
                    let index = slots.iter().position(|p| p.get("name") == prior)?;
                    let key = before.get(index)?.get("generic").text();
                    same_bounds(scope, name, key)?;
                    scope.meaning(key).ok()?
                } else {
                    let value = marker(owner, default)?;
                    accepts(doc, rules, name, &value)?;
                    value
                };
                scope.name(name, value);
            }
        }
    }
    shape(doc, target, scope).ok()
}

/// A default equal to an earlier parameter must not add any unchecked requirements.
fn same_bounds(scope: &Scope, name: &str, key: &str) -> Option<()> {
    let earlier = scope.open.iter().find(|p| p.name == key)?;
    let later = scope.open.iter().find(|p| p.name == name)?;
    let implied = later.traits.iter().all(|path| earlier.traits.contains(path));
    (implied && later.equalities.is_empty()).then_some(())
}

/// A parameter already in the exposed subject cannot independently take a default.
fn mentions(ty: &Json, name: &str) -> bool {
    match ty {
        Json::List(items) => items.iter().any(|one| mentions(one, name)),
        Json::Object(items) => {
            ty.get("generic").text() == name || items.values().any(|one| mentions(one, name))
        }
        _ => false,
    }
}

/// Standard traits implemented by every integer width, including primitive index types.
const INTEGER_TRAITS: &[&str] = &[
    "std::marker::Copy",
    "std::marker::Send",
    "std::marker::Sync",
    "std::marker::Unpin",
    "std::clone::Clone",
    "std::fmt::Debug",
    "std::default::Default",
    "std::cmp::PartialEq",
    "std::cmp::Eq",
    "std::cmp::PartialOrd",
    "std::cmp::Ord",
    "std::hash::Hash",
];

/// The arguments of a trait with no type arguments or associated constraints.
fn lifetimes(path: &Json) -> Option<&[Json]> {
    let args = path.get("args");
    if *args == Json::Null {
        return Some(&[]);
    }
    let ("angle_bracketed", list) = args.only() else { return None };
    let args = list.get("args").items();
    let only_lifetimes = args.iter().all(|arg| arg.only().0 == "lifetime");
    (only_lifetimes && list.get("constraints").items().is_empty()).then_some(args)
}

/// An implementation available for every independent choice of the requested lifetimes.
fn covers(block: &Json, count: usize) -> bool {
    let rules = block.get("generics");
    if rules.get("params").items().len() != count
        || !rules.get("where_predicates").items().is_empty()
    {
        return false;
    }

    let Some(args) = lifetimes(block.get("trait")) else { return false };
    args.len() == count && args.iter().all(|arg| independent(block, arg.get("lifetime").text()))
}

/// Every requirement on an otherwise unconstrained trailing parameter needs a concrete witness.
fn accepts(doc: Doc, rules: &Json, name: &str, value: &Shape) -> Option<()> {
    let bounds = asked(rules).ok()?.into_iter().find(|(key, _)| key == name)?.1;
    for bound in bounds {
        let one = bound.get("trait_bound");
        let path = one.get("trait");
        if one.get("modifier").text() != "none" {
            return None;
        }
        let count = lifetimes(path)?.len();

        if count == 0
            && matches!(value, Shape::Int(_))
            && requirement(doc, path).is_some_and(|p| INTEGER_TRAITS.contains(&p.as_str()))
        {
            continue;
        }
        let (owner, item) = doc.item(path.get("id"))?;
        let ids = item.get("inner").get("trait").get("implementations").items();
        let mut items = ids.iter().filter_map(|id| owner.item(id));

        let found = items.any(|(part, item)| {
            let block = item.get("inner").get("impl");
            !block.get("is_negative").is_true()
                && covers(block, count)
                && marker(part, block.get("for")).as_ref() == Some(value)
        });

        if !found {
            return None;
        }
    }
    Some(())
}
