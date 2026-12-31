//! Other names for types, such as `io::Result<T>`.

use std::collections::HashMap;

use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Item, Json, Shape};

/// An alias that forwards its parameters in order to a named type.
pub(super) fn alias(doc: Doc, inner: &Json) -> Item {
    let ty = inner.get("type");
    let mut scope = Scope::default();
    let params = inner.get("generics").get("params").items();
    let mut expected = Vec::new();
    for param in params {
        if param.get("kind").only().0 == "type" {
            let name = param.get("name").text();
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
            if args == expected && expected.len() == params.len() {
                return Item::Alias(Shape::Type(path, Vec::new()));
            }
        }
    }
    Item::Other(format!("another name for `{}`", spelling(ty)))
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
    let Some((_, item)) = doc.item(path.get("id")) else {
        return ty.clone();
    };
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
