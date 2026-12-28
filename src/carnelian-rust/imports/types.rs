//! Types of a crate, with their functions.

use std::collections::BTreeMap;

use crate::imports::api::RustType;
use crate::imports::public::Doc;
use crate::imports::shapes::{shape, Shape};
use crate::imports::signatures::{has_choice, signature};
use crate::imports::Json;

/// A struct or an enum, which `inner` describes.
pub fn rust_type(doc: &Doc, path: &str, inner: &Json) -> RustType {
    let mut found = RustType {
        path: path.to_owned(),
        is_clone: false,
        is_error: false,
        is_shared: false,
        borrows: has_lifetime(inner),
        item: None,
        functions: BTreeMap::new(),
    };

    let generics = inner.get("generics");
    let mut shared = 0;
    for id in inner.get("impls").items() {
        let Some(one) = doc.item(id).map(|item| item.get("inner").get("impl")) else {
            continue;
        };
        if *one.get("trait") != Json::Null {
            shared += usize::from(is_auto(one, "Send")) + usize::from(is_auto(one, "Sync"));
            implements(doc, one, &mut found);
            continue;
        }

        // Its own functions. One that several blocks have, for some of its forms, is that of none.
        for id in one.get("items").items() {
            let public = doc.item(id).filter(|item| item.get("visibility").text() == "public");
            let Some((item, ("function", inner))) =
                public.map(|item| (item, item.get("inner").only()))
            else {
                continue;
            };

            // Those that only some of its forms have are not for every value.
            let made = match has_choice(generics) || is_for_some(one) {
                true => Err("it belongs to one form of a type that has several".to_owned()),
                false => signature(doc, inner, Some((path, one))),
            };
            found.functions.insert(item.get("name").text().to_owned(), made);
        }
    }
    found.is_shared = shared == 2;
    found
}

/// Whether a block says that a type has this trait, which Rust finds out by itself.
fn is_auto(one: &Json, name: &str) -> bool {
    let path = one.get("trait").get("path").text();
    path.rsplit("::").next() == Some(name) && !one.get("is_negative").is_true()
}

/// Whether a block of functions is only for values that last as long as the program.
fn is_for_some(one: &Json) -> bool {
    let args = one.get("for").get("resolved_path").get("args").get("angle_bracketed");
    args.get("args").items().iter().any(|arg| arg.get("lifetime").text() == "'static")
}

/// Notes what a type can do because it implements a trait.
fn implements(doc: &Doc, one: &Json, found: &mut RustType) {
    let path = one.get("trait").get("path").text();

    // A rule for every type says nothing about this one.
    if *one.get("blanket_impl") != Json::Null || one.get("is_negative").is_true() {
        return;
    }
    match path.rsplit("::").next().unwrap_or(path) {
        "Clone" => found.is_clone = true,
        "Error" => found.is_error = true,
        "Iterator" => found.item = item_of(doc, one),
        _ => {}
    }
}

/// What an iterator gives.
fn item_of(doc: &Doc, one: &Json) -> Option<Shape> {
    let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
    let mut items = items.filter(|item| item.get("name").text() == "Item");
    let ty = items.next()?.get("inner").get("assoc_type").get("type");
    shape(doc, ty, None).ok()
}

/// Whether a type has a lifetime.
fn has_lifetime(inner: &Json) -> bool {
    let params = inner.get("generics").get("params").items();
    params.iter().any(|param| param.get("kind").only().0 == "lifetime")
}
