//! Which items can be seen from outside, and under which path.

use std::collections::{BTreeMap, HashSet};

use crate::imports::rustdoc::docs::{root_of, Doc, Docs};
use crate::imports::{Json, STANDARD};

/// The modules of the standard library that a program can take something from.
const MODULES: [&str; 26] = [
    "char",
    "clone",
    "cmp",
    "collections",
    "convert",
    "default",
    "env",
    "error",
    "ffi",
    "fmt",
    "fs",
    "hash",
    "io",
    "iter",
    "marker",
    "mem",
    "net",
    "num",
    "ops",
    "path",
    "process",
    "str",
    "string",
    "sync",
    "thread",
    "time",
];

/// An item that can be seen, with the path that a program uses for it.
type Seen<'a> = (String, usize, &'a Json);

/// The items that can be seen, each with its path, its part and its number there. Notes the paths.
pub fn seen_in(docs: &mut Docs, name: &str) -> Option<Vec<(String, usize, String)>> {
    let doc = Doc { docs, at: 0 };
    let mut found = Vec::new();
    walk(doc, root_of(doc)?, name, &mut HashSet::new(), &mut found);
    found.sort_by_key(|(path, ..)| (path.matches("::").count(), path.clone()));

    // The shortest path is the one that a type has.
    let mut known_as = BTreeMap::new();
    for (path, at, item) in &found {
        if let Some(written) = (Doc { docs, at: *at }).written_at(item.get("id")) {
            known_as.entry(written).or_insert(path.clone());
        }
    }

    let found = found.into_iter();
    let found = found.filter_map(|(path, at, item)| Some((path, at, item.get("id").id()?)));
    let found = found.collect();
    docs.known_as = known_as;
    Some(found)
}

/// Libraries defining public types or modules re-exported by this crate.
pub fn re_exports(doc: &Json) -> Vec<String> {
    let (index, paths) = (doc.get("index"), doc.get("paths"));
    let uses = index.entries().map(|(_, item)| item).filter(|item| is_there(item));
    let uses = uses.map(|item| item.get("inner").get("use"));

    let mut names = Vec::new();
    for one in uses {
        let Some(id) = one.get("id").id() else { continue };
        let item = paths.get(&id);
        let kind = item.get("kind").text();
        if *index.get(&id) != Json::Null
            || !one.get("is_glob").is_true() && !matches!(kind, "struct" | "enum" | "module")
        {
            continue;
        }

        if let Some(name) = item.get("path").items().first() {
            if !matches!(name.text(), "std" | "core" | "alloc") {
                names.push(name.text().to_owned());
            }
        }
    }

    names.sort();
    names.dedup();
    names
}

/// Collects what a module shows, with what it takes from others by `pub use`.
fn walk<'a>(
    doc: Doc<'a>,
    module: &'a Json,
    path: &str,
    seen: &mut HashSet<(usize, Option<String>, String)>,
    found: &mut Vec<Seen<'a>>,
) {
    if !seen.insert((doc.at, module.get("id").id(), path.to_owned())) {
        return;
    }

    for id in module.get("inner").get("module").get("items").items() {
        // Of the project itself something private is there, too, so that a message can say what it is.
        let is_seen = |item: &Json| doc.is_own() && !is_unstable(item) || is_there(item);
        let Some((_, item)) = doc.item(id).filter(|(_, item)| is_seen(item)) else {
            continue;
        };
        let (kind, inner) = item.get("inner").only();
        if kind == "use" && !doc.shows(item) {
            continue;
        }
        let is_all = inner.get("is_glob").is_true();

        // `pub use` shows an item under a name of its own, or all that is in a module.
        let (name, at, item) = match kind {
            "use" => match doc.item(inner.get("id")) {
                Some((at, other)) if is_all => {
                    walk(at, other, path, seen, found);
                    continue;
                }
                Some((at, other)) if !at.shows(other) => continue,
                Some((at, other)) => (inner.get("name").text(), at, other),

                // What it takes from another crate is known by its name alone.
                None if is_all => continue,
                None => (inner.get("name").text(), doc, item),
            },
            _ => (item.get("name").text(), doc, item),
        };

        let is_first = path == STANDARD;
        if is_first && !MODULES.contains(&name) {
            continue;
        }
        let path = format!("{path}::{name}");
        if item.get("inner").only().0 == "module" && at.shows(item) {
            walk(at, item, &path, seen, found);
        }
        found.push((path, at.at, item));
    }
}

/// Whether a program may use an item: it is public, and Rust promises to keep it.
pub fn is_there(item: &Json) -> bool {
    let is_open = item.get("visibility").text() == "public";
    is_open && !is_unstable(item)
}

/// Whether Rust may still take an item back.
pub fn is_unstable(item: &Json) -> bool {
    let mut marks = item.get("attrs").items().iter().map(|one| one.get("other").text());
    marks.any(|mark| mark.starts_with("#[attr = Stability") && mark.contains("level: Unstable"))
}
