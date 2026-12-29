//! The result of awaiting a Rust call.

use crate::imports::rustdoc::docs::Doc;
use crate::imports::Json;

/// Whether a call must be awaited, and what it gives then.
pub fn awaited(doc: Doc, function: &Json) -> (bool, Json) {
    let output = function.get("sig").get("output");
    if function.get("header").get("is_async").is_true() {
        return (true, output.clone());
    }

    let bounds = output.get("impl_trait").items();
    for bound in bounds {
        let of = bound.get("trait_bound").get("trait");
        if is_future(doc, of) {
            let args = of.get("args").get("angle_bracketed");
            for one in args.get("constraints").items() {
                if one.get("name").text() == "Output" {
                    return (true, one.get("binding").get("equality").get("type").clone());
                }
            }
        }
    }

    match named(doc, output.get("resolved_path")) {
        Some(ty) => (true, ty),
        None => (false, output.clone()),
    }
}

/// Only the standard Future trait, not a namesake or IntoFuture.
fn is_future(doc: Doc, of: &Json) -> bool {
    matches!(
        doc.path(of.get("id")).as_deref(),
        Some("core::future::future::Future" | "core::future::Future" | "std::future::Future")
    )
}

/// The associated output of a concrete future with an unconditional implementation.
fn named(doc: Doc, path: &Json) -> Option<Json> {
    let (here, item) = doc.item(path.get("id"))?;
    if here.at != doc.at || *path.get("args") != Json::Null {
        return None;
    }

    let ids = item.get("inner").only().1.get("impls").items();
    for (doc, item) in ids.iter().filter_map(|id| doc.item(id)) {
        let one = item.get("inner").get("impl");
        if !is_future(doc, one.get("trait")) || *one.get("blanket_impl") != Json::Null {
            continue;
        }

        let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
        let (_, output) =
            items.into_iter().find(|(_, item)| item.get("name").text() == "Output")?;
        return Some(output.get("inner").get("assoc_type").get("type").clone());
    }
    None
}
