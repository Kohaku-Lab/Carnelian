//! The shared indexing implementations of the standard collections with default parameters.

use crate::imports::{Api, Impl, Item, Shape};

/// The standard API, including the indexing counterparts of collection lookups.
pub(in crate::imports) fn standard() -> Api {
    let mut api = super::read(super::STANDARD);
    for name in ["HashMap", "BTreeMap", "VecDeque"] {
        let path = format!("std::collections::{name}");
        if let Some(rule) = collection(&api, &path) {
            api.impls.push(rule);
        }
    }
    api
}

/// `Index` uses the key, bounds and borrowed item of the corresponding `get` method.
fn collection(api: &Api, path: &str) -> Option<Impl> {
    let Item::Type(ty) = api.items.get(path)? else { return None };
    let get = ty.functions.get("get")?.as_ref().ok()?;
    let [(_, key)] = get.params.as_slice() else { return None };
    let Shape::Maybe(item) = &get.gives else { return None };
    let Shape::OpenRef(value) = item.as_ref() else { return None };

    let args = ty.open.iter().cloned().map(Shape::Open).collect();
    Some(Impl {
        of: "std::ops::Index".into(),
        target: Shape::Type(path.into(), args),
        item: Some(key.clone()),
        open: get.open.clone(),
        associated: [("Output".into(), Shape::Open(value.clone()))].into(),
    })
}
