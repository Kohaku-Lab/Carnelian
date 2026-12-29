//! Which items of a crate can be seen from outside, and under which path.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::imports::api::Item;
use crate::imports::signatures::signature;
use crate::imports::types::rust_type;
use crate::imports::Json;

/// What rustdoc wrote, with the path of each item that can be seen.
pub struct Doc<'a> {
    index: &'a Json,
    /// The shortest path of an item, by its number.
    pub paths: HashMap<usize, String>,
}

impl<'a> Doc<'a> {
    /// The item with a number, if rustdoc says something about it.
    pub fn item(&self, id: &Json) -> Option<&'a Json> {
        match self.index.get(&id.number().to_string()) {
            Json::Null => None,
            item => Some(item),
        }
    }
}

/// Every item that can be seen, by its path. A program calls the crate `name`.
pub fn public(doc: &Json, name: &str) -> Option<BTreeMap<String, Item>> {
    let mut read = Doc { index: doc.get("index"), paths: HashMap::new() };
    let root = read.item(doc.get("root"))?;

    // The paths first, because a signature may name what comes later.
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    walk(&read, root, name, &mut seen, &mut found);
    found.sort_by_key(|(path, _)| (path.matches("::").count(), path.clone()));
    for (path, item) in &found {
        read.paths.entry(item.get("id").number()).or_insert_with(|| path.clone());
    }

    let items = found.into_iter().map(|(path, item)| {
        let made = made_of(&read, &path, item);
        (path, made)
    });
    Some(items.collect())
}

/// Collects what a module shows, with what it takes from others by `pub use`.
fn walk<'a>(
    doc: &Doc<'a>,
    module: &'a Json,
    path: &str,
    seen: &mut HashSet<(usize, String)>,
    found: &mut Vec<(String, &'a Json)>,
) {
    if !seen.insert((module.get("id").number(), path.to_owned())) {
        return;
    }

    for id in module.get("inner").get("module").get("items").items() {
        let Some(item) = doc.item(id).filter(|item| item.get("visibility").text() == "public")
        else {
            continue;
        };
        let (kind, inner) = item.get("inner").only();
        let is_all = inner.get("is_glob").is_true();

        // `pub use` shows an item under a name of its own, or all that is in a module.
        let (name, item) = match kind {
            "use" => match doc.item(inner.get("id")) {
                Some(other) if is_all => {
                    walk(doc, other, path, seen, found);
                    continue;
                }
                Some(other) => (inner.get("name").text(), other),

                // What it takes from another crate is known by its name alone.
                None if is_all => continue,
                None => (inner.get("name").text(), item),
            },
            _ => (item.get("name").text(), item),
        };

        let path = format!("{path}::{name}");
        if item.get("inner").only().0 == "module" {
            walk(doc, item, &path, seen, found);
        }
        found.push((path, item));
    }
}

/// An item in the words of the language.
fn made_of(doc: &Doc, path: &str, item: &Json) -> Item {
    let (kind, inner) = item.get("inner").only();

    match kind {
        "struct" | "enum" => Item::Type(rust_type(doc, path, inner)),
        "function" => Item::Function(signature(doc, inner, None)),
        "module" => Item::Other("a module"),
        "use" => Item::Other("of another crate"),
        "trait" => Item::Other("a trait"),
        "macro" | "proc_macro" => Item::Other("a macro"),
        "constant" | "static" => Item::Other("a constant"),
        "type_alias" => Item::Other("another name for a type"),
        _ => Item::Other("no type and no function"),
    }
}
