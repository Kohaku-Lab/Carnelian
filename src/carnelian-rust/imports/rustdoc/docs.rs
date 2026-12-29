//! Which items can be seen from outside, and under which path.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::rustdoc::signatures::signature;
use crate::imports::rustdoc::types::{impls_of_trait, rust_trait, rust_type};
use crate::imports::{Api, Impl, Item, Json, Shape, STANDARD};

/// The modules of the standard library that a program can take something from.
const MODULES: [&str; 23] = [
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
    "net",
    "ops",
    "path",
    "process",
    "str",
    "string",
    "thread",
    "time",
];

/// What rustdoc wrote about one crate, or about several that belong together.
pub struct Docs<'a> {
    parts: Vec<Part<'a>>,
    /// The path that a program can use, by the one where something is written.
    known_as: BTreeMap<String, String>,
    /// What Rust brings along, unless that is what is read.
    standard: Option<&'a Api>,
}

/// What it wrote about one of them.
struct Part<'a> {
    index: &'a Json,
    paths: &'a Json,
    /// The numbers of its items, by the paths where they are written.
    written: HashMap<String, String>,
}

/// One part, in whose numbers the item at hand speaks.
#[derive(Clone, Copy)]
pub struct Doc<'a> {
    docs: &'a Docs<'a>,
    at: usize,
}

/// An item that can be seen, with the path that a program uses for it.
type Seen<'a> = (String, usize, &'a Json);

impl<'a> Doc<'a> {
    /// The item with a number, and the part that it is in.
    pub fn item(self, id: &Json) -> Option<(Doc<'a>, &'a Json)> {
        let part = &self.docs.parts[self.at];
        match part.index.get(&id.id()?) {
            Json::Null => {}
            item => return Some((self, item)),
        }

        // One of another part is known by where it is written.
        let written = self.written_at(id)?;
        self.docs.parts.iter().enumerate().find_map(|(at, part)| {
            let id = part.written.get(&written)?;
            Some((Doc { at, ..self }, part.index.get(id))).filter(|(_, item)| **item != Json::Null)
        })
    }

    /// The path where something is written.
    fn written_at(self, id: &Json) -> Option<String> {
        let path = self.docs.parts[self.at].paths.get(&id.id()?).get("path");
        let path: Vec<&str> = path.items().iter().map(Json::text).collect();
        (!path.is_empty()).then(|| path.join("::"))
    }

    /// Whether a type has a lifetime. Of one that nobody knows it may have one.
    pub fn has_lifetime(self, id: &Json) -> bool {
        if let Some((_, item)) = self.item(id) {
            let params = item.get("inner").only().1.get("generics").get("params").items();
            return params.iter().any(|one| one.get("kind").only().0 == "lifetime");
        }

        let path = self.path(id).unwrap_or_default();
        let standard = self.docs.standard.and_then(|api| api.items.get(&path));
        let is_known = ["Option", "Result", "String", "Vec"];
        match standard {
            Some(Item::Type(one)) => one.borrows,
            _ => !is_known.contains(&path.rsplit("::").next().unwrap_or(&path)),
        }
    }

    /// The path that a program can use for something. For what nobody can reach, the one where it is
    /// written.
    pub fn path(self, id: &Json) -> Option<String> {
        let written = self.written_at(id)?;
        let near = self.docs.known_as.get(&written);
        let standard = || self.docs.standard.and_then(|api| api.known_as.get(&written));
        Some(near.or_else(standard).cloned().unwrap_or(written))
    }
}

/// Everything that can be seen in these parts, of which the first is the crate that a program calls `name`.
pub fn read<'a>(parts: &[&'a Json], name: &str, standard: Option<&'a Api>) -> Option<Api> {
    let parts = parts.iter().map(|doc| part(doc)).collect();
    let mut docs = Docs { parts, known_as: BTreeMap::new(), standard };

    // The paths first, because a signature may name what comes later.
    let found = seen_in(&mut docs, name)?;

    // The items, in the words of the language.
    let (mut items, mut impls) = (BTreeMap::new(), Vec::new());
    for (path, at, id) in found {
        let item = docs.parts[at].index.get(&id);
        let made = made_of(Doc { docs: &docs, at }, &path, item, &mut impls);

        // A trait and the macro that derives it have one name.
        let is_macro = |one: &Item| matches!(one, Item::Other(what) if what == "a macro");
        match items.get(&path) {
            Some(one) if !is_macro(one) && is_macro(&made) => {}
            _ => drop(items.insert(path, made)),
        }
    }

    if standard.is_none() {
        impls.retain(|one| is_needed(one, &items));
    }
    for path in items.keys() {
        docs.known_as.entry(path.clone()).or_insert_with(|| path.clone());
    }
    impls.sort_by(|one: &Impl, other| (&one.of, &one.target).cmp(&(&other.of, &other.target)));
    impls.dedup();
    Some(Api { items, impls, known_as: docs.known_as })
}

/// The items that can be seen, each with its path, its part and its number there. Notes the paths.
fn seen_in(docs: &mut Docs, name: &str) -> Option<Vec<(String, usize, String)>> {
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

/// The other crates of which this one shows everything as its own, by the names of their libraries.
pub fn shown_whole(doc: &Json) -> Vec<String> {
    let (index, paths) = (doc.get("index"), doc.get("paths"));
    let uses = index.entries().map(|(_, item)| item).filter(|item| is_there(item));
    let uses = uses.map(|item| item.get("inner").get("use"));

    let ids = uses.filter(|one| one.get("is_glob").is_true()).filter_map(|one| one.get("id").id());
    let far = ids.filter(|id| *index.get(id) == Json::Null);
    let mut names: Vec<String> = far
        .filter_map(|id| match paths.get(&id).get("path").items() {
            [name] => Some(name.text().to_owned()),
            _ => None,
        })
        .collect();

    names.sort();
    names.dedup();
    names
}

/// What rustdoc wrote about one crate.
fn part(doc: &Json) -> Part<'_> {
    let (index, paths) = (doc.get("index"), doc.get("paths"));
    let written = paths.entries().map(|(id, one)| {
        let path: Vec<&str> = one.get("path").items().iter().map(Json::text).collect();
        (path.join("::"), id.to_owned())
    });

    // An item that is only named here is in the index of another part.
    let written = written.filter(|(_, id)| *index.get(id) != Json::Null).collect();
    Part { index, paths, written }
}

/// The module that a crate is.
fn root_of<'a>(doc: Doc<'a>) -> Option<&'a Json> {
    let items = doc.docs.parts[doc.at].index.entries().map(|(_, item)| item);
    let mut roots = items.filter(|one| one.get("inner").get("module").get("is_crate").is_true());
    roots.next()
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
        let Some((_, item)) = doc.item(id).filter(|(_, item)| is_there(item)) else {
            continue;
        };
        let (kind, inner) = item.get("inner").only();
        let is_all = inner.get("is_glob").is_true();

        // `pub use` shows an item under a name of its own, or all that is in a module.
        let (name, at, item) = match kind {
            "use" => match doc.item(inner.get("id")) {
                Some((at, other)) if is_all => {
                    walk(at, other, path, seen, found);
                    continue;
                }
                Some((_, other)) if !is_there(other) => continue,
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
        if item.get("inner").only().0 == "module" {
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

/// Whether a program can ask for a rule of the standard library: it knows the type and the trait.
fn is_needed(one: &Impl, items: &BTreeMap<String, Item>) -> bool {
    let is_known = matches!(&one.target, Shape::Type(path, _) if items.contains_key(path));
    is_known && items.contains_key(&one.of)
}

/// An item in the words of the language. Notes which types have which traits.
fn made_of(doc: Doc, path: &str, item: &Json, impls: &mut Vec<Impl>) -> Item {
    let (kind, inner) = item.get("inner").only();
    let other = |what: &str| Item::Other(what.to_owned());

    match kind {
        "struct" | "enum" => Item::Type(rust_type(doc, path, inner, impls)),
        "function" => Item::Function(signature(doc, item, None)),
        "trait" => {
            impls_of_trait(doc, inner, impls);
            Item::Trait(rust_trait(doc, inner))
        }

        "module" => other("a module"),
        "use" => other("of another crate"),
        "macro" | "proc_macro" => other("a macro"),
        "constant" => match shape(doc, inner.get("type"), &Scope::default()) {
            Ok(shape) => Item::Constant(shape),
            Err(_) => other("a constant that the language has no type for"),
        },
        "static" => other("a value that others may change"),
        "type_alias" => other("another name for a type"),
        _ => other("no type and no function"),
    }
}
