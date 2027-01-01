//! The names that a file takes from crates.

use crate::check::checker::Checker;
use crate::check::crates::generics::IO_ERROR;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Api, Callable, Item, Shape, STANDARD};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::tree::OWN;
use crate::types::builtins::ERRORS;
use crate::types::Type;

/// What Rust brings along under other names. All of it is in `std`.
const PARTS: [&str; 2] = ["alloc", "core"];

/// What a name from a crate means.
#[derive(Clone, Debug)]
pub enum Taken {
    /// A type, by its path.
    Type(String),
    /// A function with its path, or why the language cannot call it.
    Function(String, Box<Callable>),
    /// A trait, by its path.
    Trait(String),
    /// A macro, which only `@derive` can name.
    Derive(String),
    /// A name whose import failed.
    Missing,
}

/// A message is evaluated before the log level is checked.
fn log_call(path: &str) -> Taken {
    let mut sig = crate::imports::Signature::direct(None, Shape::Nothing);
    sig.params.push(("message".into(), Shape::Text));
    Taken::Function(format!("{path}!"), Box::new(Ok(sig)))
}

impl Checker {
    /// Notes the names of one import.
    pub fn import(&mut self, import: &tree::Import) {
        let Some(first) = import.path.first() else {
            return;
        };
        if PARTS.contains(&first.text.as_str()) {
            let message = format!("`{}` is a part of `std`", first.text);
            return self.wrong_type(
                first.span,
                message,
                "take it from there",
                "rust.std".to_owned(),
            );
        }

        // The crate, unless nobody could read it.
        let api = match self.apis.get(&first.text) {
            _ if first.text == STANDARD => Api::standard().clone(),
            Some(Ok(api)) => api.clone(),
            Some(Err(missing)) => {
                if self.found.iter().any(|wrong| wrong.message == missing.message) {
                    return;
                }

                let wrong = Diagnostic::new(Kind::Name, first.span, missing.message.clone());
                let wrong = match missing.repair.clone() {
                    Some((means, write)) => wrong.or(means, write),
                    None => wrong,
                };
                return self.found.push(wrong);
            }

            None => {
                let message = format!("nobody looked into the crate `{}`", first.text);
                return self.wrong(Kind::Name, first.span, message);
            }
        };

        let path: Vec<&str> = import.path.iter().map(|name| name.text.as_str()).collect();
        for one in &import.names {
            if let Some(taken) = self.taken_from(&api, &path.join("::"), &one.name) {
                if let Taken::Type(path) = &taken {
                    self.rust_variants(path);
                }
                self.name_taken(one.known_as(), taken);
            }
        }
    }

    /// What `name` is in the module `path` of a crate. When it is nothing to use, that is said.
    fn taken_from(&mut self, api: &Api, path: &str, name: &tree::Name) -> Option<Taken> {
        let (full, text) = (format!("{path}::{}", name.text), &name.text);

        match api.items.get(&full) {
            Some(Item::Type(one)) if one.path == IO_ERROR => {
                let message = "this error is called `IoError` in the language".to_owned();
                self.wrong_type(name.span, message, "write that", "raise IoError".to_owned());
                None
            }

            Some(Item::Type(one)) => Some(Taken::Type(one.path.clone())),
            Some(Item::Alias(Shape::Type(path, args))) if args.is_empty() => {
                let response = full == "axum::response::Response" && path == "axum::http::Response";
                Some(Taken::Type(if response { full } else { path.clone() }))
            }
            Some(Item::Trait(_)) => Some(Taken::Trait(full)),
            Some(Item::Function(signature)) => {
                Some(Taken::Function(full, Box::new(signature.clone())))
            }

            Some(Item::Other(what)) if what == "a log message" => Some(log_call(&full)),
            Some(Item::Other(what)) if what == "a macro" || what == "of another crate" => {
                Some(Taken::Derive(full))
            }

            Some(Item::Constant(_) | Item::Other(_) | Item::Alias(_)) => {
                let what = match api.items.get(&full) {
                    Some(Item::Other(what)) => what,
                    Some(Item::Alias(_)) => "a type that the language has no words for",
                    _ => "a constant",
                };

                let message = match path.starts_with(OWN) {
                    true => format!("`{text}` is {what}"),
                    false => format!("`{text}` is {what}, and a file takes types and functions"),
                };
                self.wrong(Kind::Name, name.span, message);
                None
            }

            None => {
                let inside = format!("{path}::");
                let names = api.items.keys().filter_map(|key| key.strip_prefix(&inside));
                let known = names.filter(|name| !name.contains("::"));
                self.unknown(name.span, format!("`{path}` has no `{text}`"), text, known);
                None
            }
        }
    }

    /// Keep a failed import under its local name, alongside the names that did resolve.
    pub fn missing_imports(&mut self, imports: &[tree::Import]) {
        for one in imports.iter().flat_map(|import| &import.names) {
            let name = &one.known_as().text;
            if !self.near.contains_key(name) && !self.taken.contains_key(name) {
                self.taken.insert(name.clone(), Taken::Missing);
            }
        }
    }

    /// Whether an import has already explained why a name is unknown.
    pub fn missing_import(&self, name: &str) -> bool {
        matches!(self.taken.get(name), Some(Taken::Missing))
    }

    /// Lets a name mean something from a crate.
    fn name_taken(&mut self, name: &tree::Name, taken: Taken) {
        let text = name.text.as_str();
        let is_of_the_language = Type::NAMES.contains(&text) || ERRORS.contains(&text);

        if is_of_the_language || self.taken.contains_key(text) {
            let message = match is_of_the_language {
                true => format!("`{text}` is a type of the language"),
                false => format!("there is another `{text}` above"),
            };
            let write = format!("{text} as Other");
            return self.wrong_type(name.span, message, "give it another name", write);
        }
        self.taken.insert(text.to_owned(), taken);
    }

    /// The name that the file has for the type of a crate, or its path when it has none.
    pub fn name_of(&self, path: &str) -> String {
        if path == IO_ERROR {
            return "IoError".to_owned();
        }
        let is_it = |taken: &Taken| matches!(taken, Taken::Type(one) if one == path);
        let mut names = self.taken.iter().filter(|(_, taken)| is_it(taken));
        names.next().map_or(path, |(name, _)| name).to_owned()
    }

    /// The path of the type of a crate that `name` means.
    pub fn taken_type(&self, name: &str) -> Option<&str> {
        match self.taken.get(name) {
            Some(Taken::Type(path)) => Some(path),
            _ => None,
        }
    }

    /// The path of the trait of a crate that `name` means.
    pub fn taken_trait(&self, name: &str) -> Option<&str> {
        match self.taken.get(name) {
            Some(Taken::Trait(path)) => Some(path),
            _ => None,
        }
    }

    /// Suggests imports for matching methods implemented by the receiver's crate.
    pub(super) fn suggest_trait(&mut self, ty: &Type, name: &tree::Name) -> bool {
        let Some(one) = ty.foreign() else { return false };
        let Some((root, _)) = one.path.split_once("::") else { return false };
        let Some(api) = self.api(root) else { return false };
        let mut paths = Vec::new();
        for (path, item) in &api.items {
            let Item::Trait(contract) = item else { continue };
            let Some(Ok(method)) = contract.functions.get(&name.text) else { continue };
            if method.is_method() && self.has_rust_trait(ty, path) {
                paths.push(path.as_str());
            }
        }

        let label = match paths.len() {
            0 => return false,
            1 => "the trait",
            _ => "these traits",
        };
        let traits = paths.iter().filter_map(|p| p.rsplit_once("::"));
        let names = traits.clone().map(|(_, name)| format!("`{name}`")).collect::<Vec<_>>();

        let message = format!("`{}` comes from {label} {}", name.text, names.join(", "));
        let mut wrong = Diagnostic::new(Kind::Name, name.span, message);
        for (module, name) in traits {
            let write = format!("from rust.{} import {name}", module.replace("::", "."));
            wrong = wrong.or("import the trait", write);
        }

        self.found.push(wrong);
        true
    }

    /// Whether `name` is an error of a crate.
    pub fn is_taken_error(&self, name: &str) -> bool {
        let ty = self.taken_type(name).and_then(|path| self.rust_type(path, Vec::new()));
        ty.is_some_and(|ty| self.has_rust_trait(&ty, "std::error::Error"))
    }

    /// Whether an imported error can travel with a replacement error between threads.
    pub fn portable_error(&self, path: &str) -> bool {
        let Some(ty) = self.rust_type(path, Vec::new()) else { return false };
        ["std::error::Error", "std::marker::Send", "std::marker::Sync"]
            .iter()
            .all(|of| self.has_rust_trait(&ty, of))
    }

    /// Says that an error of a crate, by its path, has no name here to pass it on under.
    pub fn error_without_name(&mut self, path: &str, span: Span) {
        let (module, name) = path.rsplit_once("::").unwrap_or(("", path));
        let message = format!("`{path}` goes to the caller, and has no name in this file");
        let write = format!("from rust.{} import {name}", module.replace("::", "."));

        let wrong = Diagnostic::new(Kind::Error, span, message).or("take it from the crate", write);
        self.found.push(wrong.or("raise an error of your own", "or raise SomeError(...)"));
    }
}
