//! Types that a function leaves open, and what Rust asks of them.

use std::collections::BTreeMap;

use crate::imports::rustdoc::aliases::{result, types_of, Parts};
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::shapes::{chosen_by_call, shape};
use crate::imports::{Bounds, CallKind, Closure, Equality, Json, Open, Shape};

/// What Rust itself finds out about a type, and every value that a program gives away can do.
const EVERY: [&str; 6] = ["Clone", "Debug", "Send", "Sized", "Sync", "Unpin"];

/// How `AsRef<Path>` is written down, which a text has and a `PathBuf`.
pub const PATH_LIKE: &str = "AsRef<Path>";
/// A byte slice or the UTF-8 bytes of a text.
pub const BYTE_LIKE: &str = "AsRef<[u8]>";

/// What the names in a signature mean.
#[derive(Clone, Default)]
pub struct Scope {
    pub me: Option<Shape>,
    names: BTreeMap<String, Shape>,
    /// The types that whoever uses it has to choose.
    pub open: Vec<Open>,
}

impl Scope {
    /// Whether an associated type determines this parameter.
    pub fn defines(&self, name: &str) -> bool {
        let mut all = self.open.iter().flat_map(|one| &one.equalities);
        all.any(|eq| eq.shape.has(&|one| matches!(one, Shape::Open(key) if key == name)))
    }

    /// What a name stands for.
    pub fn meaning(&self, name: &str) -> Result<Shape, String> {
        let found = match name {
            "Self" => self.me.clone(),
            _ => self.names.get(name).cloned(),
        };
        found.ok_or_else(chosen_by_call)
    }

    /// Lets a name of a block mean the open type `of` of the type that the block is for.
    pub fn name(&mut self, name: &str, of: Shape) {
        self.names.insert(name.to_owned(), of);
    }

    /// Reads what stands in the brackets of a function or a block, and behind its `where`.
    pub fn read(&mut self, doc: Doc, generics: &Json) -> Result<(), String> {
        let asked = asked(generics)?;
        let known = self.names.clone();

        // `K: Borrow<Q>` lets a text be looked up where the keys are texts. Then `Q` is what `K` is.
        for (name, bounds) in &asked {
            for bound in bounds.iter().filter(|one| tail(one) == "Borrow") {
                let of = types_of(bound.get("trait_bound").get("trait"));
                let ty = of.first().ok_or("missing `Borrow` target")?;
                let of = ty.get("generic").text();
                if of.is_empty() {
                    super::associated::borrowed_item(doc, self, &asked, name, ty)?;
                    continue;
                }

                let own = known.get(name).cloned().unwrap_or(Shape::Open(name.clone()));
                self.names.insert(of.to_owned(), own);
            }
        }

        // Every other name is open, until something says that it stands for a type of the language.
        let borrowed = self.names.clone();
        let fresh: Vec<_> = asked.iter().filter(|(n, _)| !borrowed.contains_key(n)).collect();
        for (name, _) in &fresh {
            self.names.insert(name.clone(), Shape::Open(name.clone()));
        }

        // One may be made of another, so the last ones are read first.
        for _ in 0..2 {
            for (name, bounds) in fresh.iter().rev() {
                if bounds.iter().any(|one| view_bound(doc, one).is_some()) {
                    continue;
                }
                if let Some(made) = converted_of(doc, bounds, self)? {
                    self.names.insert(name.clone(), made);
                }
            }
        }

        self.add_bounds(doc, &asked)
    }

    /// Collects trait requirements for parameters still open after conversion.
    fn add_bounds(&mut self, doc: Doc, asked: &[(String, Vec<&Json>)]) -> Result<(), String> {
        for (name, bounds) in asked {
            let Some(Shape::Open(of)) = self.names.get(name).cloned() else {
                continue;
            };

            let (traits, equalities) = traits(doc, bounds, self)?;
            match self.open.iter_mut().find(|one| one.name == of) {
                Some(one) => {
                    let new = traits.into_iter().filter(|of| !one.traits.contains(of));
                    let new: Vec<String> = new.collect();
                    one.traits.extend(new);
                    one.equalities.extend(equalities);
                }
                None => self.open.push(Open { name: of, traits, equalities }),
            }
        }
        Ok(())
    }
}

/// Each name in these brackets, with everything that is asked of it.
fn asked(generics: &Json) -> Result<Vec<(String, Vec<&Json>)>, String> {
    let mut found: Vec<(String, Vec<&Json>)> = Vec::new();
    for param in generics.get("params").items() {
        let (kind, inner) = param.get("kind").only();
        match kind {
            "lifetime" => {}

            // `impl Trait` in a parameter says there what it is.
            "type" if inner.get("is_synthetic").is_true() => {}
            "type" => {
                let bounds = inner.get("bounds").items().iter().collect();
                found.push((param.get("name").text().to_owned(), bounds));
            }
            _ => return Err("it is for a number that the call does not say".to_owned()),
        }
    }

    // The rules behind `where`, which may also be about a name of the block around it.
    for rule in generics.get("where_predicates").items() {
        let ("bound_predicate", rule) = rule.only() else {
            continue;
        };
        let name = rule.get("type").get("generic").text();
        if name.is_empty() {
            return Err("it asks more of its types than the language can say".to_owned());
        }

        let bounds = rule.get("bounds").items().iter();
        match found.iter_mut().find(|(one, _)| one == name) {
            Some((_, all)) => all.extend(bounds),
            None => found.push((name.to_owned(), bounds.collect())),
        }
    }
    Ok(found)
}

/// The last part of the trait that something asks for.
fn tail(bound: &Json) -> &str {
    let path = bound.get("trait_bound").get("trait").get("path").text();
    path.rsplit("::").next().unwrap_or(path)
}

/// A borrowed view that more than one type can supply.
pub fn view_bound(doc: Doc, bound: &Json) -> Option<&'static str> {
    if tail(bound) != "AsRef" {
        return None;
    }
    let of = types_of(bound.get("trait_bound").get("trait"));
    let ty = of.first()?;
    if ty.get("slice").get("primitive").text() == "u8" {
        return Some(BYTE_LIKE);
    }
    let path = doc.path(ty.get("resolved_path").get("id"))?;
    (path == "std::path::Path").then_some(PATH_LIKE)
}

/// The paths of the traits that are asked for.
pub(super) fn traits(
    doc: Doc,
    bounds: &[&Json],
    scope: &Scope,
) -> Result<(Vec<String>, Vec<Equality>), String> {
    let mut found = Vec::new();
    let mut equalities = Vec::new();
    for bound in bounds {
        let (kind, one) = bound.only();
        if tail(bound) == "Borrow" || (kind == "outlives" && one.text() == "'static") {
            continue;
        }
        if kind != "trait_bound" {
            return Err("it asks how long a type lasts".to_owned());
        }

        if one.get("modifier").text() == "maybe" {
            found.push("?Sized".to_owned());
            continue;
        }
        let of = one.get("trait");
        if let Some(view) = view_bound(doc, bound) {
            found.push(view.to_owned());
            continue;
        }

        if !types_of(of).is_empty() || of.get("args").get("parenthesized") != &Json::Null {
            return Err("it asks more of its types than the language can say".to_owned());
        }
        equalities.extend(super::associated::constraints(doc, of, scope)?);
        found.push(super::docs::requirement(doc, of).unwrap_or_else(|| tail(bound).to_owned()));
    }
    Ok((found, equalities))
}

/// The type of the language that can always be given where `impl` one of these is asked for.
pub fn converted(doc: Doc, bounds: &[Json], scope: &Scope) -> Result<Option<Shape>, String> {
    converted_of(doc, &bounds.iter().collect::<Vec<&Json>>(), scope)
}

/// The same for the bounds of a name.
fn converted_of(doc: Doc, bounds: &[&Json], scope: &Scope) -> Result<Option<Shape>, String> {
    let is_known = |one: &&&Json| {
        let is_borrowed = one.get("trait_bound").get("modifier").text() == "maybe";
        !is_borrowed && !EVERY.contains(&tail(one)) && one.only().0 == "trait_bound"
    };
    let asked: Vec<&&Json> = bounds.iter().filter(is_known).collect();
    let [bound] = asked.as_slice() else { return Ok(None) };

    let of = bound.get("trait_bound").get("trait");
    let first = types_of(of).first().copied().unwrap_or(&Json::Null);
    match tail(bound) {
        "AsRef" => Ok(as_ref(doc, first)),
        "RangeBounds" | "SampleRange" => super::associated::range(doc, of, first, scope),
        "Into" => match shape(doc, first, scope)? {
            Shape::Type(path, _) if path == "std::path::PathBuf" => Ok(Some(Shape::OwnText)),
            Shape::Type(path, _) if path == "std::ffi::OsString" => Ok(Some(Shape::OwnText)),
            one => Ok(Some(one)),
        },

        "ToString" => Ok(Some(Shape::Text)),
        "IntoIterator" => {
            let rules = of.get("args").get("angle_bracketed").get("constraints").items();
            let item = rules.iter().find(|one| one.get("name").text() == "Item");
            let item = item.map(|one| one.get("binding").get("equality").get("type"));
            let item = shape(doc, item.unwrap_or(&Json::Null), scope)?.owned();
            Ok((rules.len() == 1).then(|| Shape::List(Box::new(item))))
        }

        "FnOnce" if bounds.iter().any(|one| tail(one) == "Clone") => {
            Err("it can copy a function that takes its captures".to_owned())
        }

        "Fn" | "FnMut" | "FnOnce" => {
            let needs = Bounds {
                kind: match tail(bound) {
                    "FnOnce" => CallKind::FnOnce,
                    "FnMut" => CallKind::FnMut,
                    _ => CallKind::Fn,
                },
                is_static: bounds.iter().any(|one| one.get("outlives").text() == "'static"),
                send: bounds.iter().any(|one| tail(one) == "Send"),
                sync: bounds.iter().any(|one| tail(one) == "Sync"),
            };

            function(doc, of.get("args").get("parenthesized"), scope, needs).map(Some)
        }
        _ => Ok(None),
    }
}

/// What is given where `AsRef<T>` is asked for.
fn as_ref(doc: Doc, ty: &Json) -> Option<Shape> {
    if ty.get("primitive").text() == "str" {
        return Some(Shape::Text);
    }
    if ty.get("slice").get("primitive").text() == "u8" {
        return Some(Shape::Bytes);
    }

    let path = doc.path(ty.get("resolved_path").get("id"))?;
    ["std::path::Path", "std::ffi::OsStr", "std::ffi::os_str::OsStr"]
        .contains(&path.as_str())
        .then_some(Shape::Text)
}

/// A function that the crate calls.
fn function(doc: Doc, args: &Json, scope: &Scope, bounds: Bounds) -> Result<Shape, String> {
    let takes = args.get("inputs").items().iter().map(|one| shape(doc, one, scope));
    let takes = takes.collect::<Result<Vec<Shape>, String>>()?;

    let output = args.get("output");
    let (gives, raises) = match result(doc, output) {
        Some(Parts::Named(value, error)) => (shape(doc, &value, scope)?, Some(error)),
        Some(Parts::Written(value, error)) => match shape(doc, &error, scope)? {
            Shape::Type(path, _) => (shape(doc, &value, scope)?, Some(path)),
            _ => return Err("it calls a function that may fail with any error".to_owned()),
        },
        None => (shape(doc, output, scope)?, None),
    };

    if bounds.is_static && raises.is_some() {
        return Err("it keeps a function that may fail".to_owned());
    }
    match gives.clone().owned() == gives {
        true => Ok(Shape::Function(Box::new(Closure { bounds, takes, gives, raises }))),
        false => Err("it calls a function that lends something".to_owned()),
    }
}
