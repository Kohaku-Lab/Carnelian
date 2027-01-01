//! The type positions that a shortened Rust name keeps or fixes.

use crate::imports::rustdoc::aliases::marker;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::{defaults_to_unit, required, said};
use crate::imports::{Json, Shape};

/// A default that cannot be compared by identity in this signature.
const UNKNOWN: &str = "with a default argument that cannot be checked here";

/// Type parameters without the lifetime slots, with a single trailing group of defaults.
pub(super) fn positions(def: &Json) -> Option<Vec<&Json>> {
    let mut hidden = false;
    let mut positions = Vec::new();
    for param in def.get("generics").get("params").items() {
        match param.get("kind").only().0 {
            "lifetime" => continue,
            "type" if !hidden || !required(param) => positions.push(param),
            _ => return None,
        }
        hidden = !required(param);
    }
    Some(positions)
}

/// Visible arguments must preserve every omission allowed by the original name.
pub(in crate::imports::rustdoc) fn alias_prefix(
    def: Option<&Json>,
    params: &[Json],
) -> Option<usize> {
    let Some(def) = def else { return Some(params.len()) };
    let slots = positions(def)?;
    let visible = said(def);
    for (at, slot) in slots.iter().take(visible).enumerate() {
        if defaults_to_unit(slot) && !params.get(at).is_some_and(defaults_to_unit) {
            return None;
        }
    }
    Some(visible)
}

/// The actual value of a type argument, before integer widths or marker paths are discarded.
fn argument(doc: Doc, ty: &Json, scope: &Scope) -> Option<Shape> {
    match ty.only() {
        ("generic", name) => scope.meaning(name.text()).ok(),
        _ => marker(doc, ty),
    }
}

/// The declared default, possibly referring to an earlier argument of this same type.
fn expected(
    doc: Doc,
    owner: Doc,
    slots: &[&Json],
    args: &[&Json],
    at: usize,
    scope: &Scope,
) -> Option<Shape> {
    let default = slots.get(at)?.get("kind").get("type").get("default");
    let ("generic", key) = default.only() else { return marker(owner, default) };
    let source = slots[..at].iter().position(|slot| slot.get("name") == key)?;
    argument(doc, args.get(source)?, scope)
}

/// Every omitted type slot must agree with the value Rust would supply there.
pub(in crate::imports::rustdoc) fn check_tail(
    doc: Doc,
    owner: Doc,
    def: &Json,
    args: &[&Json],
    scope: &Scope,
) -> Result<(), &'static str> {
    let slots = positions(def).ok_or(UNKNOWN)?;
    for (at, arg) in args.iter().enumerate().skip(said(def)) {
        let default = expected(doc, owner, &slots, args, at, scope).ok_or(UNKNOWN)?;
        let actual = argument(doc, arg, scope).ok_or(UNKNOWN)?;
        if actual != default {
            return Err("with non-default type arguments");
        }
    }
    Ok(())
}
