//! Anonymous parameters and the bounds that choose their types.

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::{converted, traits, view_bound, Scope, BYTE_LIKE};
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Json, Open, Shape};

/// An argument type, with its own open parameter for `impl Trait`.
pub fn input(doc: Doc, ty: &Json, scope: &mut Scope) -> Result<Shape, String> {
    let borrow = ty.get("borrowed_ref");
    if borrow.get("is_mutable").is_true() {
        let data = borrow.get("type");
        if data.only().0 == "resolved_path" && shape(doc, data, scope) == Ok(Shape::OwnText) {
            return Ok(Shape::TypeMut("std::string::String".into(), vec![]));
        }
        if data.get("slice").get("primitive").text() == "u8" {
            return Ok(Shape::MutBytes);
        }

        if let Ok(Shape::Open(name)) = scope.meaning(data.get("generic").text()) {
            if scope
                .open
                .iter()
                .any(|p| p.name == name && p.traits.iter().any(|t| is_buffer_bound(t)))
            {
                return Ok(Shape::OpenMut(name));
            }
        }
    }

    let bounds = ty.get("impl_trait").items();
    if bounds.is_empty() {
        return shape(doc, ty, scope);
    }

    let into = if let [one] = bounds {
        let of = one.get("trait_bound").get("trait");
        if let Some(ty) = direct(doc, of, scope) {
            return Ok(ty);
        }
        conversion(doc, of, scope)
    } else {
        None
    };

    let bytes = bounds.iter().any(|one| view_bound(doc, one) == Some(BYTE_LIKE));
    if !bytes && into.is_none() {
        if let Some(known) = converted(doc, bounds, scope)? {
            return Ok(known);
        }
    }

    let (traits, equalities) = match into {
        Some(path) => (vec![format!("Into<{path}>")], vec![]),
        None => traits(doc, &bounds.iter().collect::<Vec<_>>(), scope)?,
    };
    let name = format!("#{}", scope.open.len());
    scope.open.push(Open { name: name.clone(), traits, equalities });
    Ok(Shape::Open(name))
}

/// The public BufMut trait and its definition in the bytes crate.
fn is_buffer_bound(path: &str) -> bool {
    matches!(path, "bytes::BufMut" | "bytes::buf::BufMut" | "bytes::buf::buf_mut::BufMut")
}

/// A concrete implementation of `Trait<T> for T`, such as a flag's action or short name.
fn direct(doc: Doc, of: &Json, scope: &Scope) -> Option<Shape> {
    let types = types_of(of);
    let [target] = types.as_slice() else { return None };
    let target = shape(doc, target, scope).ok()?;
    if !matches!(target, Shape::Char | Shape::Type(_, _)) {
        return None;
    }

    let (doc, item) = doc.item(of.get("id"))?;
    let ids = item.get("inner").get("trait").get("implementations").items();
    for (doc, item) in ids.iter().filter_map(|id| doc.item(id)) {
        let rule = item.get("inner").get("impl");
        let params = rule.get("generics").get("params").items();
        if !params.is_empty() || rule.get("is_negative").is_true() {
            continue;
        }

        let types = types_of(rule.get("trait"));
        let [arg] = types.as_slice() else { continue };
        let same = |ty| shape(doc, ty, &Scope::default()).as_ref() == Ok(&target);
        if same(arg) && same(rule.get("for")) {
            return Some(target);
        }
    }
    None
}

/// A named conversion target with an `Into` bound or an equivalent blanket implementation.
fn conversion(doc: Doc, of: &Json, scope: &Scope) -> Option<String> {
    let types = types_of(of);
    let [target] = types.as_slice() else { return None };
    let Shape::Type(path, args) = shape(doc, target, scope).ok()? else { return None };
    if !args.is_empty() || path == "std::path::PathBuf" {
        return None;
    }

    if is_into(doc, of) {
        return Some(path);
    }
    let (doc, item) = doc.item(of.get("id"))?;
    let ids = item.get("inner").get("trait").get("implementations").items();
    let mut rules = ids.iter().filter_map(|id| doc.item(id));
    let proves = |(doc, item): (Doc, &Json)| blanket(doc, item.get("inner").get("impl"), &path);
    rules.any(proves).then_some(path)
}

/// Whether the trait is the standard conversion trait.
fn is_into(doc: Doc, of: &Json) -> bool {
    matches!(doc.path(of.get("id")).as_deref(), Some("core::convert::Into" | "std::convert::Into"))
}

/// An unconditional `impl<I: Into<T>> Trait<T> for I` for this exact target.
fn blanket(doc: Doc, rule: &Json, target: &str) -> bool {
    let generics = rule.get("generics");
    let [param] = generics.get("params").items() else { return false };
    if rule.get("for").get("generic") != param.get("name")
        || !generics.get("where_predicates").items().is_empty()
        || rule.get("is_negative").is_true()
    {
        return false;
    }

    let [bound] = param.get("kind").get("type").get("bounds").items() else { return false };
    let into = bound.get("trait_bound").get("trait");
    let matches = |of: &Json| {
        let types = types_of(of);
        let [ty] = types.as_slice() else { return false };
        let path = ty.get("resolved_path");
        doc.path(path.get("id")).as_deref() == Some(target) && types_of(path).is_empty()
    };
    is_into(doc, into) && matches(into) && matches(rule.get("trait"))
}
