//! Other names for types, such as `io::Result<T>`.

use std::collections::HashMap;

use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Impl, Item, Json, RustType, Shape};

/// A public name for one concrete form of an otherwise unstable generic type.
pub(super) fn specialized(
    doc: Doc,
    path: &str,
    inner: &Json,
    impls: &mut Vec<Impl>,
) -> Option<Item> {
    let target = inner.get("type").get("resolved_path");
    let (doc, item) = doc.item(target.get("id"))?;
    if !super::docs::is_unstable(item) || !inner.get("generics").get("params").items().is_empty() {
        return None;
    }
    let types = types_of(target);
    let [arg] = types.as_slice() else { return None };
    if arg.get("primitive").text().is_empty() {
        return None;
    }

    let mut found = RustType { path: path.to_owned(), ..RustType::default() };
    let blocks = item.get("inner").get("struct").get("impls").items();
    for (doc, block) in blocks.iter().filter_map(|id| doc.item(id)) {
        let one = block.get("inner").get("impl");
        let on = one.get("for").get("resolved_path");
        if one.get("trait") == &Json::Null && types_of(on) == types {
            super::types::members(doc, &mut found, &[], one);
        } else if let Some(rule) = atomic_thread_rule(doc, one, path) {
            impls.push(rule);
        }
    }

    let target = shape(doc, inner.get("type"), &Scope::default()).ok()?;
    for sig in found.functions.values_mut().flatten() {
        if sig.gives == target {
            sig.gives = Shape::Type(path.to_owned(), Vec::new());
        }
    }
    (!found.functions.is_empty()).then_some(Item::Type(found))
}

/// Thread traits of stable atomic aliases backed by `Atomic<T: AtomicPrimitive>`.
fn atomic_thread_rule(doc: Doc, one: &Json, path: &str) -> Option<Impl> {
    if !path.starts_with("std::sync::atomic::") || one.get("is_negative").is_true() {
        return None;
    }
    let of = super::docs::requirement(doc, one.get("trait"))?;
    if !matches!(of.as_str(), "std::marker::Sync" | "std::marker::Send") {
        return None;
    }

    Some(Impl {
        of,
        target: Shape::Type(path.to_owned(), Vec::new()),
        open: Vec::new(),
        item: None,
        associated: Default::default(),
    })
}

/// An alias that forwards its parameters in order to a named type.
pub(super) fn alias(doc: Doc, inner: &Json) -> Item {
    let ty = inner.get("type");
    let mut scope = Scope::default();
    let params = inner.get("generics").get("params").items();
    let target = ty.get("resolved_path");
    let known = doc.item(target.get("id")).map(|(_, item)| item.get("inner").only().1);
    let Some(visible) = super::defaults::alias_prefix(known, params) else {
        return unsupported(ty);
    };
    let mut expected = Vec::new();

    for (i, param) in params.iter().enumerate() {
        let ("type", kind) = param.get("kind").only() else { return unsupported(ty) };
        let name = param.get("name").text();
        if i >= visible {
            let Some(value) = marker(doc, kind.get("default")) else { return unsupported(ty) };
            scope.name(name, value);
        } else {
            let open = Shape::Open(name.to_owned());
            scope.name(name, open.clone());
            expected.push(open);
        }
    }

    if let Ok(target) = shape(doc, ty, &scope) {
        if doc.is_own() && params.is_empty() {
            return Item::Alias(target);
        }
        if let Shape::Type(path, args) = target {
            if args == expected {
                return Item::Alias(Shape::Type(path, Vec::new()));
            }
        }
    }
    unsupported(ty)
}

/// A non-forwarding alias cannot be used as its target's constructor.
fn unsupported(ty: &Json) -> Item {
    Item::Other(format!("another name for `{}`", spelling(ty)))
}

/// A primitive or a named marker with no further arguments, under its defining identity.
pub(super) fn marker(doc: Doc, ty: &Json) -> Option<Shape> {
    let mut doc = doc;
    let mut actual = ty;
    for _ in 0..16 {
        match actual.only() {
            ("primitive", _) => return shape(doc, actual, &Scope::default()).ok(),
            ("resolved_path", path) if *path.get("args") == Json::Null => {
                let id = path.get("id");
                if let Some((owner, item)) = doc.item(id) {
                    if let ("type_alias", alias) = item.get("inner").only() {
                        if !alias.get("generics").get("params").items().is_empty() {
                            return None;
                        }
                        actual = alias.get("type");
                        doc = owner;
                        continue;
                    }
                }

                return Some(Shape::Type(doc.path(id)?, Vec::new()));
            }
            _ => return None,
        }
    }
    None
}

/// The Rust target in a diagnostic for an alias that needs more than direct substitution.
fn spelling(ty: &Json) -> String {
    let (kind, value) = ty.only();
    match kind {
        "generic" | "primitive" => value.text().to_owned(),
        "resolved_path" => {
            let name = value.get("path").text();
            let args = types_of(value).into_iter().map(spelling).collect::<Vec<_>>();

            if args.is_empty() {
                name.to_owned()
            } else {
                format!("{name}<{}>", args.join(", "))
            }
        }
        _ => kind.to_owned(),
    }
}

/// The public `std::io` name for an I/O item defined in `core` or `alloc`.
pub(super) fn io_path(written: &str) -> Option<String> {
    let (module, name) = written.rsplit_once("::")?;
    let public = match module {
        "core::io::error" => matches!(name, "Error" | "Result"),
        "core::io::write" => name == "Write",
        "core::io::seek" => matches!(name, "Seek" | "SeekFrom"),
        "core::io::io_slice" => matches!(name, "IoSlice" | "IoSliceMut"),

        "alloc::io::read" => name == "Read",
        "alloc::io::buf_read" => name == "BufRead",
        "alloc::io::util" => matches!(name, "Bytes" | "Lines" | "Split"),
        "alloc::io::buffered::bufreader" => name == "BufReader",
        "alloc::io::buffered::bufwriter" => name == "BufWriter",
        "alloc::io::buffered::linewriter" => name == "LineWriter",
        _ => false,
    };
    public.then(|| format!("std::io::{name}"))
}

/// `io::Result`, where it is written. Other crates only name it.
const IO_RESULT: &str = "std::io::error::Result";
/// The error in it.
const IO_ERROR: &str = "std::io::Error";

/// The returned type and any error with its concrete or open arguments.
pub(super) fn failure(
    doc: Doc,
    output: &Json,
    scope: &Scope,
) -> Result<(Json, Option<String>, Vec<Shape>), String> {
    let (value, error) = match result(doc, output) {
        Some(Parts::Named(value, error)) => return Ok((value, Some(error), Vec::new())),
        Some(Parts::Written(value, error)) => (value, error),
        None => return Ok((output.clone(), None, Vec::new())),
    };

    match shape(doc, &error, scope) {
        Ok(Shape::Type(path, args)) => Ok((value, Some(path), args)),
        Ok(Shape::Nothing) if error.only().0 == "tuple" => {
            Ok((value, Some(crate::imports::UNIT_ERROR.to_owned()), Vec::new()))
        }
        _ => Ok((value, Some(crate::imports::IGNORED_ERROR.to_owned()), Vec::new())),
    }
}

/// The two types of a `Result`.
pub enum Parts {
    /// The value, and the error, each with the part that they are written in.
    Written(Json, Json),
    /// The value, and the path of the error.
    Named(Json, String),
}

/// The type behind another name, as often as there is one.
pub fn resolved(doc: Doc, ty: &Json) -> Json {
    let path = ty.get("resolved_path");
    let Some((owner, item)) = doc.item(path.get("id")) else {
        return ty.clone();
    };
    if !doc.same_part(owner) {
        return ty.clone();
    }
    let ("type_alias", alias) = item.get("inner").only() else {
        return ty.clone();
    };

    // What stands for each of its open types.
    let given = types_of(path);
    let params = alias.get("generics").get("params").items().iter();
    let params = params.filter(|one| one.get("kind").only().0 == "type").enumerate();
    let chosen = params.filter_map(|(at, one)| {
        let default = one.get("kind").get("type").get("default");
        let value = given.get(at).copied().unwrap_or(default);
        Some((one.get("name").text().to_owned(), value.clone())).filter(|(_, ty)| *ty != Json::Null)
    });
    replaced(alias.get("type"), &chosen.collect())
}

/// The value and the error of a `Result`, under whatever name.
pub fn result(doc: Doc, output: &Json) -> Option<Parts> {
    let is_io = |ty: &Json| {
        let id = ty.get("resolved_path").get("id");
        doc.path(id).is_some_and(|path| path == IO_RESULT || path == "std::io::Result")
    };
    if let (true, [value]) = (is_io(output), types_of(output.get("resolved_path")).as_slice()) {
        return Some(Parts::Named((*value).clone(), IO_ERROR.to_owned()));
    }

    let path = output.get("resolved_path");
    if doc.path(path.get("id")).as_deref() == Some("std::thread::Result") {
        let args = types_of(path);
        let [value] = args.as_slice() else { return None };
        return Some(Parts::Named((*value).clone(), crate::imports::PANIC_ERROR.to_owned()));
    }

    let output = resolved(doc, output);
    let path = output.get("resolved_path");
    if path.get("path").text().rsplit("::").next() != Some("Result") {
        return None;
    }
    match types_of(path).as_slice() {
        [value, error] => Some(Parts::Written((*value).clone(), (*error).clone())),
        _ => None,
    }
}

/// The types in the brackets of a path.
pub fn types_of(path: &Json) -> Vec<&Json> {
    let args = path.get("args").get("angle_bracketed").get("args").items();
    args.iter().map(|arg| arg.get("type")).filter(|ty| **ty != Json::Null).collect()
}

/// A type with others in place of its open ones.
pub(super) fn replaced(ty: &Json, chosen: &HashMap<String, Json>) -> Json {
    match ty {
        Json::Object(entries) => {
            if let Some(one) = chosen.get(ty.get("generic").text()) {
                return one.clone();
            }
            let entries = entries.iter().map(|(name, one)| (name.clone(), replaced(one, chosen)));
            Json::Object(entries.collect())
        }
        Json::List(items) => Json::List(items.iter().map(|one| replaced(one, chosen)).collect()),
        other => other.clone(),
    }
}
