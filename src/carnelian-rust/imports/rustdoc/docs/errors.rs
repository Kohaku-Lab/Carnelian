//! Implementations of errors returned through a re-export but not re-exported themselves.

use std::collections::{BTreeMap, BTreeSet};

use crate::imports::rustdoc::docs::{Doc, Docs};
use crate::imports::rustdoc::types::rule;
use crate::imports::{Impl, Item};

/// Records the traits of concrete errors without adding any new names to the public API.
pub(super) fn originals(docs: &Docs, items: &BTreeMap<String, Item>, impls: &mut Vec<Impl>) {
    let mut paths = BTreeSet::new();
    let mut note = |one: &crate::imports::Callable| {
        if let Some(path) = one.as_ref().ok().and_then(|sig| sig.raises.as_ref()) {
            if !items.contains_key(path) {
                paths.insert(path.clone());
            }
        }
    };

    for item in items.values() {
        match item {
            Item::Function(one) => note(one),
            Item::Type(one) => one.functions.values().for_each(&mut note),
            Item::Trait(one) => one.functions.values().for_each(&mut note),
            _ => {}
        }
    }

    for (at, part) in docs.parts.iter().enumerate().skip(1) {
        for path in &paths {
            let Some(id) = part.written.get(path) else { continue };
            let inner = part.index.get(id).get("inner").only().1;
            if !inner.get("generics").get("params").items().is_empty() {
                continue;
            }

            let doc = Doc { docs, at };
            let ids = inner.get("impls").items().iter();
            for (doc, item) in ids.filter_map(|id| doc.item(id)) {
                impls.extend(rule(doc, item.get("inner").get("impl")));
            }
        }
    }
}
