//! What rustdoc wrote, item by item.

mod conversions;
mod errors;
mod futures;
mod inputs;
mod seen;
mod services;
mod unpin;

use std::collections::{BTreeMap, HashMap};

use crate::imports::rustdoc::aliases::io_path;
use crate::imports::rustdoc::data::data;
use crate::imports::rustdoc::docs::seen::seen_in;
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::rustdoc::signatures::signature;
use crate::imports::rustdoc::types::{impls_of_trait, rust_type};
use crate::imports::{Api, Impl, Item, Json, RustType, Shape};

pub use conversions::{from_text, map_input, requirement};
pub use futures::awaited;
pub use inputs::{input, own_types, query_keys};
pub use seen::{is_unstable, re_exports};
pub use unpin::projected;

/// The text that marks what stands in for a `.crn` file while the project is looked into.
pub const STAND_IN: &str = "carnelian: of a `.crn` file";

/// What rustdoc wrote about one crate, or about several that belong together.
pub struct Docs<'a> {
    parts: Vec<Part<'a>>,
    /// The path that a program can use, by the one where something is written.
    known_as: BTreeMap<String, String>,
    /// What Rust brings along, unless that is what is read.
    standard: Option<&'a Api>,
    /// Whether this is the project itself, of which a program sees more than others do.
    is_own: bool,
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

impl<'a> Doc<'a> {
    /// Whether two IDs belong to the same rustdoc index.
    pub(super) fn same_part(self, other: Doc) -> bool {
        self.at == other.at
    }

    /// Whether it is the project itself.
    pub fn is_own(self) -> bool {
        self.docs.is_own
    }

    /// Whether a program may use an item: it is open to it, and Rust promises to keep it.
    pub fn shows(self, item: &Json) -> bool {
        let is_open = match item.get("visibility").text() {
            "public" => true,
            "crate" => self.docs.is_own,
            _ => false,
        };
        is_open && !is_unstable(item)
    }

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
    pub(super) fn written_at(self, id: &Json) -> Option<String> {
        let path = self.docs.parts[self.at].paths.get(&id.id()?).get("path");
        let path: Vec<&str> = path.items().iter().map(Json::text).collect();
        (!path.is_empty()).then(|| path.join("::"))
    }

    /// A reference-counted byte buffer, including a re-export under a different name.
    pub fn is_buffer(self, id: &Json) -> bool {
        self.written_at(id).as_deref() == Some("bytes::bytes::Bytes")
    }

    /// Whether a type has a lifetime. Of one that nobody knows it may have one.
    pub fn has_lifetime(self, id: &Json) -> bool {
        if let Some((_, item)) = self.item(id) {
            let params = item.get("inner").only().1.get("generics").get("params").items();
            return params.iter().any(|one| one.get("kind").only().0 == "lifetime");
        }

        if self.is_buffer(id) {
            return false;
        }
        let path = self.path(id).unwrap_or_default();
        let standard = self.docs.standard.and_then(|api| api.items.get(&path));
        let is_known = ["Option", "Result", "String", "Vec"];
        match standard {
            Some(Item::Type(one)) => one.lifetimes > 0,
            _ => !is_known.contains(&path.rsplit("::").next().unwrap_or(&path)),
        }
    }

    /// The path that a program can use for something. For what nobody can reach, the one where it is
    /// written.
    pub fn path(self, id: &Json) -> Option<String> {
        let written = self.written_at(id)?;
        let near = self.docs.known_as.get(&written);
        let standard = || self.docs.standard.and_then(|api| api.known_as.get(&written));
        Some(near.or_else(standard).cloned().or_else(|| io_path(&written)).unwrap_or(written))
    }
}

/// Everything that can be seen in these parts, of which the first is the crate that a program calls `name`. With
/// `is_own` that is the project itself.
pub fn read<'a>(
    parts: &[&'a Json],
    name: &str,
    standard: Option<&'a Api>,
    is_own: bool,
) -> Option<Api> {
    let parts = parts.iter().map(|doc| part(doc)).collect();
    let mut docs = Docs { parts, known_as: BTreeMap::new(), standard, is_own };

    // The paths first, because a signature may name what comes later.
    let found = seen_in(&mut docs, name)?;

    // The items, in the words of the language.
    let (mut items, mut impls) = (BTreeMap::new(), Vec::new());
    let mut derives = BTreeMap::new();
    for (path, at, id) in found {
        let item = docs.parts[at].index.get(&id);
        let doc = Doc { docs: &docs, at };
        if let Some(origin) = derive_path(doc, item) {
            derives.insert(path.clone(), origin);
        }
        let made = made_of(doc, &path, item, &mut impls);

        // A trait and the macro that derives it have one name.
        let is_macro = |one: &Item| matches!(one, Item::Other(what) if what == "a macro");
        match items.get(&path) {
            Some(Item::Trait(_)) if derives.contains_key(&path) => {}
            Some(one) if !is_macro(one) && is_macro(&made) => {}
            Some(Item::Type(_)) if matches!(made, Item::Function(Err(_))) => {}
            _ => drop(items.insert(path, made)),
        }
    }

    if standard.is_none() {
        impls.retain(|one| is_needed(one, &items));
    } else if docs.parts.len() > 1 {
        errors::originals(&docs, &items, &mut impls);
    }
    for path in items.keys() {
        docs.known_as.entry(path.clone()).or_insert_with(|| path.clone());
    }
    impls.sort_by(|one: &Impl, other| (&one.of, &one.target).cmp(&(&other.of, &other.target)));
    impls.dedup();
    Some(Api { items, derives, impls, known_as: docs.known_as })
}

/// The original path of a derive, including a re-export beside a same-named trait.
fn derive_path(doc: Doc, item: &Json) -> Option<String> {
    let id = match item.get("inner").only() {
        ("use", one) => one.get("id"),
        ("proc_macro", _) => item.get("id"),
        _ => return None,
    };
    let entry = doc.docs.parts[doc.at].paths.get(&id.id()?);
    (entry.get("kind").text() == "proc_derive").then(|| doc.written_at(id))?
}

/// What rustdoc wrote about one crate.
fn part(doc: &Json) -> Part<'_> {
    let (index, paths) = (doc.get("index"), doc.get("paths"));
    // `core::char` is a module and also the name of a type that Rust brings along.
    let named = paths.entries().filter(|(_, one)| one.get("kind").text() != "primitive");
    let written = named.map(|(id, one)| {
        let path: Vec<&str> = one.get("path").items().iter().map(Json::text).collect();
        (path.join("::"), id.to_owned())
    });

    // An item that is only named here is in the index of another part.
    let written = written.filter(|(_, id)| *index.get(id) != Json::Null).collect();
    Part { index, paths, written }
}

/// The module that a crate is.
pub fn root_of<'a>(doc: Doc<'a>) -> Option<&'a Json> {
    let items = doc.docs.parts[doc.at].index.entries().map(|(_, item)| item);
    let mut roots = items.filter(|one| one.get("inner").get("module").get("is_crate").is_true());
    roots.next()
}

/// Whether a program can ask for a rule of the standard library: it knows the type and the trait.
fn is_needed(one: &Impl, items: &BTreeMap<String, Item>) -> bool {
    let known = |ty: &Shape| matches!(ty, Shape::Type(path, _) if items.contains_key(path));
    let right = Impl::binary(&one.of) && one.item.as_ref().is_some_and(known);
    (known(&one.target) || right) && items.contains_key(&one.of)
}

/// The reason given by `#[must_use]`, or an empty string for the bare attribute.
pub(super) fn must_use(item: &Json) -> Option<String> {
    let mut attrs = item.get("attrs").items().iter().map(|attr| attr.get("must_use"));
    let reason = attrs.find(|one| **one != Json::Null)?.get("reason").text();
    Some(reason.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Public data, constructors and methods of a struct or enum.
fn structure(doc: Doc, path: &str, item: &Json, impls: &mut Vec<Impl>) -> RustType {
    let (kind, inner) = item.get("inner").only();
    let mut one = rust_type(doc, path, inner, impls);
    one.must_use = must_use(item);
    one.non_exhaustive = item.get("attrs").items().iter().any(|a| a.text() == "non_exhaustive");
    if kind == "struct" && !one.non_exhaustive {
        one.tuple = super::data::tuple(doc, &one, inner);
        super::data::tuple_views(doc, &mut one, inner);
        one.is_unit =
            item.get("visibility").text() == "public" && inner.get("kind").text() == "unit";
    }
    one.data = data(doc, kind, inner, &mut one.unavailable);
    one
}

/// A message at one of the five levels offered by the log crate.
fn is_log(doc: Doc, item: &Json) -> bool {
    let Some(place) = doc.written_at(item.get("id")) else { return false };
    let Some(name) = place.strip_prefix("log::") else { return false };
    !doc.is_own() && matches!(name, "trace" | "debug" | "info" | "warn" | "error")
}

/// An item in the words of the language. Notes which types have which traits.
fn made_of(doc: Doc, path: &str, item: &Json, impls: &mut Vec<Impl>) -> Item {
    let (kind, inner) = item.get("inner").only();
    let other = |what: &str| Item::Other(what.to_owned());

    if doc.is_own() {
        if item.get("docs").text() == STAND_IN {
            return other("declared in a `.crn` file, so `from .` takes it");
        }
        if !doc.shows(item) {
            let place = item.get("visibility").get("restricted").get("path").text();
            return Item::Other(format!("private to `crate{place}`"));
        }
    }

    match kind {
        "struct" | "enum" => {
            if item.get("deprecation") != &Json::Null {
                return other("a type its crate marks as outdated");
            }
            Item::Type(structure(doc, path, item, impls))
        }

        "function" => Item::Function(match services::serving(doc, item) {
            Some(service) => Ok(service),
            None => signature(doc, item, None),
        }),
        "trait" => {
            impls_of_trait(doc, inner, impls);
            Item::Trait(inputs::trait_info(doc, inner))
        }

        "module" => other("a module"),
        "use" => other("of another crate"),
        "macro" if is_log(doc, item) => other("a log message"),
        "macro" | "proc_macro" => other("a macro"),
        "constant" => match shape(doc, inner.get("type"), &Scope::default()) {
            Ok(shape) => Item::Constant(shape),
            Err(_) => other("a constant that the language has no type for"),
        },

        "static" => other("a value that others may change"),
        "type_alias" => super::aliases::specialized(doc, path, inner, impls)
            .unwrap_or_else(|| super::aliases::alias(doc, inner)),
        _ => other("no type and no function"),
    }
}
