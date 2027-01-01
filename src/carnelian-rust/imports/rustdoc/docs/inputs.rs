//! Anonymous parameters and the bounds that choose their types.

use std::collections::BTreeMap;

use crate::imports::rustdoc::aliases::{resolved, types_of};
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::{converted, traits, view_bound, Scope, BYTE_LIKE};
use crate::imports::rustdoc::shapes::shape;
use crate::imports::rustdoc::signatures::{signature, Block};
use crate::imports::rustdoc::types::rust_trait;
use crate::imports::{Json, Open, Receiver, RustTrait, Shape};

/// Trait declarations and the concrete text methods offered by external crates.
pub(super) fn trait_info(doc: Doc, inner: &Json) -> RustTrait {
    let mut info = rust_trait(doc, inner);
    if doc.docs.standard.is_some() {
        text_methods(doc, inner, &mut info);
    }
    info
}

/// Direct methods of a concrete implementation on borrowed text.
fn text_methods(doc: Doc, inner: &Json, info: &mut RustTrait) {
    let mut seen = std::collections::BTreeSet::new();
    for id in inner.get("implementations").items() {
        let Some((doc, imp)) = doc.item(id) else { continue };
        let block = imp.get("inner").get("impl");
        let target = block.get("for");
        let reference = target.get("borrowed_ref");
        let borrowed = reference.get("type").get("primitive").text() == "str"
            && !reference.get("is_mutable").is_true()
            && reference.get("lifetime").text() != "'static";
        if !borrowed && target.get("primitive").text() != "str" {
            continue;
        }

        let generics = block.get("generics");
        if generics.get("params").items().iter().any(|p| p.get("kind").only().0 != "lifetime")
            || !generics.get("where_predicates").items().is_empty()
        {
            continue;
        }
        info.on_text = true;
        let mut scope = Scope::default();
        scope.me = Some(Shape::Text);
        let owner = Block { scope, declaration: block };

        for item in block.get("items").items().iter().filter_map(|id| doc.item(id)) {
            let (doc, item) = item;
            let name = item.get("name").text();
            if !info.functions.contains_key(name) {
                continue;
            }
            let Ok(mut sig) = signature(doc, item, Some(&owner)) else { continue };
            let expected = if borrowed { Receiver::UsesUp } else { Receiver::Looks };
            if sig.receiver != Some(expected) {
                continue;
            }

            sig.receiver = Some(Receiver::Looks);
            if borrowed && matches!(sig.gives, Shape::Type(..) | Shape::Iterator(_)) {
                sig.lends_itself = true;
            }
            if seen.insert(name.to_owned()) {
                info.text.insert(name.to_owned(), sig);
            } else {
                info.text.remove(name);
            }
        }
    }
}

/// The names of the types in the brackets of a function.
pub fn own_types(function: &Json) -> Vec<String> {
    let own = function.get("generics").get("params").items().iter();
    let own = own.filter(|one| {
        let (kind, ty) = one.get("kind").only();
        kind == "type" && !ty.get("is_synthetic").is_true()
    });
    own.map(|one| one.get("name").text().to_owned()).collect()
}

/// The key types determined by same-type lookups in a hashed collection.
pub fn query_keys(
    doc: Doc,
    asked: &mut [(String, Vec<&Json>)],
    names: &mut BTreeMap<String, Shape>,
    open: &mut [Open],
) -> Result<(), String> {
    for (query, bounds) in asked {
        let Some(Shape::Open(key)) = query_key(doc, bounds, names) else { continue };
        if names.contains_key(query) {
            return Err("conflicting lookup types".into());
        }
        let required = open.iter_mut().find(|o| o.name == key).ok_or("missing key type")?;
        required.traits.push("std::cmp::Eq".into());
        names.insert(query.clone(), Shape::Open(key));
    }
    Ok(())
}

/// A hashed lookup through the key's own equivalent borrowed representation.
fn query_key(doc: Doc, bounds: &mut Vec<&Json>, known: &BTreeMap<String, Shape>) -> Option<Shape> {
    let path = |bound: &&Json| doc.written_at(bound.get("trait_bound").get("trait").get("id"));
    let at = bounds.iter().position(|b| path(b).as_deref() == Some("equivalent::Equivalent"))?;
    let target = bounds[at].get("trait_bound").get("trait");
    let types = types_of(target);
    let [key] = types.as_slice() else { return None };
    let key = known.get(key.get("generic").text())?.clone();
    if !matches!(key, Shape::Open(_)) {
        return None;
    }

    let hashes = bounds.iter().any(|b| path(b).as_deref() == Some("core::hash::Hash"));
    let unsized_key = bounds.iter().any(|b| b.get("trait_bound").get("modifier").text() == "maybe");
    if !hashes || !unsized_key {
        return None;
    }
    bounds.remove(at);
    Some(key)
}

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
        return concrete_input(doc, ty, scope);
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

/// The input shape, including the exact referent inside an optional borrow.
fn concrete_input(doc: Doc, ty: &Json, scope: &Scope) -> Result<Shape, String> {
    let input = shape(doc, ty, scope)?;
    let Shape::Maybe(inner) = &input else { return Ok(input) };
    if !matches!(**inner, Shape::Text | Shape::Bytes) {
        return Ok(input);
    }

    let ty = resolved(doc, ty);
    let parts = types_of(ty.get("resolved_path"));
    let Some(part) = parts.first() else { return Ok(input) };
    let part = resolved(doc, part);
    let data = part.get("borrowed_ref").get("type");
    match shape(doc, data, scope) {
        Ok(one @ (Shape::OwnText | Shape::OwnBytes)) => {
            Ok(Shape::Maybe(Box::new(Shape::Seen(Box::new(one)))))
        }
        _ => Ok(input),
    }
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
