//! The type positions that a shortened Rust name keeps or fixes.

use crate::imports::rustdoc::aliases::marker;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::{defaults_to_unit, required, said, shape};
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

/// Generic arguments do not allow the deref coercions available to ordinary call arguments.
pub(in crate::imports::rustdoc) fn argument_shape(
    doc: Doc,
    ty: &Json,
    scope: &Scope,
) -> Result<Shape, String> {
    let found = shape(doc, ty, scope)?;
    let referent = ty.get("borrowed_ref").get("type");
    if *referent != Json::Null {
        let valid = match found {
            Shape::Text => referent.get("primitive").text() == "str",
            Shape::Bytes => referent.get("slice").get("primitive").text() == "u8",
            _ => true,
        };
        if !valid {
            return Err("a borrowed type argument that requires a conversion".to_owned());
        }
    }
    Ok(found)
}

/// Omit known standard defaults when only the public summary of the type is available.
pub(in crate::imports::rustdoc) fn standard_count(doc: Doc, path: &str, args: &[&Json]) -> usize {
    let n = args.len();
    let expected = match (path, n) {
        ("std::collections::HashMap", 3) | ("std::collections::HashSet", 2) => {
            "std::hash::RandomState"
        }
        _ => return n,
    };
    let actual = marker(doc, args[n - 1]);
    if matches!(actual, Some(Shape::Type(name, _)) if name == expected) {
        n - 1
    } else {
        n
    }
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

/// Keep explicit arguments unless Rust would supply the same type when omitted.
pub(in crate::imports::rustdoc) fn argument_count(
    doc: Doc,
    owner: Doc,
    def: &Json,
    args: &[&Json],
    scope: &Scope,
    direct: bool,
) -> Result<usize, &'static str> {
    let slots = positions(def).ok_or(UNKNOWN)?;
    let mut count = said(def);
    for (at, arg) in args.iter().enumerate().skip(count) {
        let actual = argument(doc, arg, scope);
        if actual.is_some() && actual == expected(doc, owner, &slots, args, at, scope) {
            continue;
        }

        let open = matches!(actual, Some(Shape::Open(_)));
        let dependent =
            slots.get(at).ok_or(UNKNOWN)?.get("kind").get("type").get("default").get("generic");
        if !direct || open && dependent.text().is_empty() {
            return Err("with non-default type arguments");
        }
        count = at + 1;
    }
    Ok(count)
}
