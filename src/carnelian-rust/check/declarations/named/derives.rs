//! What Rust can derive from all the fields of a class or parts of an enum.

use crate::check::checker::Checker;
use crate::check::crates::Taken;
use crate::syntax::tree::{Item, Name};
use crate::types::{is_of_project, Type};

impl Checker {
    /// The Serde contracts understood by Rust and by its derive macros.
    pub fn serde_trait(path: &str) -> bool {
        let Some((root, part)) = path.split_once("::") else { return false };
        matches!(root, "serde" | "serde_core")
            && matches!(
                part,
                "ser::Serialize"
                    | "de::Deserialize"
                    | "de::DeserializeOwned"
                    | "Serialize"
                    | "Deserialize"
            )
    }

    /// Whether the built-in type and its contents implement a Serde contract.
    pub fn serde_type(&self, ty: &Type, of: &str, all: &dyn Fn(&[&Type]) -> bool) -> Option<bool> {
        let writing = of.ends_with("::Serialize");
        Some(match ty {
            Type::Int
            | Type::Float
            | Type::Sized(_)
            | Type::Str
            | Type::Bool
            | Type::Bytes
            | Type::None => true,

            Type::Maybe(part) | Type::List(part) => all(&[part]),
            Type::Dict(key, value) => (writing || self.has_key(key)) && all(&[key, value]),
            Type::Set(part) => (writing || self.has_key(part)) && all(&[part]),
            Type::Tuple(parts) if parts.len() <= 16 => all(&parts.iter().collect::<Vec<_>>()),
            _ => return None,
        })
    }

    /// Whether an open Rust argument needs the Serde collection implementations.
    pub fn uses_serde(ty: &Type, bounds: &[String]) -> bool {
        bounds.iter().any(|of| Self::serde_trait(of)) && Self::has_collection(ty)
    }

    /// Whether a Serde operation needs an implementation from carnelian-std.
    fn has_collection(ty: &Type) -> bool {
        ty.has(&|part| matches!(part, Type::Dict(..) | Type::Set(_)))
    }

    /// Notes requests for Copy and Eq before looking at any fields.
    pub(super) fn notes_derives(&mut self, item: &Item) {
        let derives = match item {
            Item::Class(one) => &one.derives,
            Item::Enum(one) => &one.derives,
            _ => return,
        };

        for one in derives {
            if let Some(Taken::Derive(path) | Taken::Trait(path)) = self.taken.get(&one.text) {
                self.note_derived(item.name(), path.clone());
            }
        }

        if derives.iter().any(|one| one.text == "Eq") {
            self.declared_eq.insert(item.name().text.clone());
        }
        if derives.iter().any(|one| one.text == "Copy") {
            self.copied.insert(item.name().text.clone());
        }
    }

    /// Records the contracts of known macros by their original paths, not their local names.
    fn note_derived(&mut self, name: &Name, path: String) {
        let extra: &[&str] = match self.derive_origin(&path) {
            Some("serde_derive::Serialize") => &["serde_core::ser::Serialize"],
            Some("serde_derive::Deserialize") => &[
                "serde_core::de::Deserialize",
                "serde_core::de::DeserializeOwned",
                "serde::de::DeserializeOwned",
            ],
            Some("clap_derive::Parser" | "clap_derive::ValueEnum") => &[],
            _ => return,
        };

        let known = self.derived_traits.entry(name.text.clone()).or_default();
        known.extend(extra.iter().map(|one| one.to_string()));
        known.insert(path);
    }

    /// The requested derives and any Eq that the fields supply.
    pub fn data_derives(&mut self, name: &Name, written: &[Name]) -> Vec<String> {
        let mut derives = self.derived(written);
        let of = &name.text;
        let serde = self
            .derived_traits
            .get(of)
            .is_some_and(|all| all.iter().any(|path| Self::serde_trait(path)));
        if serde && self.parts_of_type(of).iter().any(|field| Self::has_collection(&field.ty)) {
            self.serde_collections = true;
        }

        let callback = self
            .parts_of_type(of)
            .iter()
            .any(|field| field.ty.has(&|ty| matches!(ty, Type::Function(_))));
        if callback {
            self.callback_derives(name, written);
        }
        if self.copied.contains(of) {
            self.check_copy(name);
        }

        if self.says(of).hash {
            derives.retain(|one| !matches!(one.as_str(), "Eq" | "Hash"));
            return derives;
        }

        self.template_derives(of, written);
        if self.has_eq(&self.own_type(of)) && self.has_equal_when_chosen(of) {
            if !derives.iter().any(|one| one == "Eq") {
                derives.push("Eq".to_owned());
            }
            return derives;
        }

        if let Some(one) = written.iter().find(|one| one.text == "Eq") {
            let message = format!("not every field of `{of}` has `Eq`");
            self.wrong_type(
                one.span,
                message,
                "use the ordinary equality instead",
                "remove `Eq`".to_owned(),
            );
        }
        derives
    }

    /// Refuses `Hash` and an order for a class that holds a template.
    fn template_derives(&mut self, of: &str, written: &[Name]) {
        let needs_key = |name: &&Name| matches!(name.text.as_str(), "Hash" | "Ord" | "PartialOrd");
        let Some(one) = written.iter().find(needs_key) else { return };
        let uses = |ty: &Type| ty.template_item().is_some();
        if self.parts_of_type(of).iter().any(|field| field.ty.has(&uses)) {
            let message = format!("a template cannot supply `{}` for `{of}`", one.text);
            self.wrong_type(one.span, message, "leave this out", format!("remove `{}`", one.text));
        }
    }

    /// Rejects derives and error classes that require traits not available on callbacks.
    fn callback_derives(&mut self, name: &Name, written: &[Name]) {
        if self.errors.contains(&name.text) {
            let message = "an error must have a printable value, not a stored function".to_owned();
            self.wrong_type(name.span, message, "store its name", "name: str".to_owned());
        }

        for one in written {
            if !matches!(one.text.as_str(), "Clone" | "Copy" | "Eq") {
                let message = format!("a function field cannot derive `{}`", one.text);
                self.wrong_type(
                    one.span,
                    message,
                    "use the ordinary clone",
                    "@derive(Clone)".to_owned(),
                );
            }
        }
    }

    /// Checks each field, including any boxed recursive part of an enum.
    fn check_copy(&mut self, name: &Name) {
        let of = &name.text;
        if self.errors.contains(of) {
            let message = format!("`{of}` keeps its cause and cannot be `Copy`");
            self.wrong_type(name.span, message, "let Rust clone it", "remove `Copy`".to_owned());
            return;
        }

        for part in self.parts_of_type(of) {
            if part.boxed || !self.has_copy(&part.ty) {
                let field = &part.name;
                let message = format!("`{of}` cannot be `Copy`: `{field}` holds {}", part.ty);
                let span = part.span.unwrap_or(name.span);
                self.wrong_type(span, message, "let Rust clone it", "remove `Copy`".to_owned());
            }
        }
    }

    /// Whether a value can be copied in Rust, possibly after choosing Copy type arguments.
    pub fn has_copy(&self, ty: &Type) -> bool {
        match ty {
            // Whoever holds an object has a pointer to it.
            Type::Class(..) => false,
            Type::Enum(one) => one.is_plain || self.copied.contains(&one.name),
            Type::Tuple(parts) => parts.iter().all(|part| self.has_copy(part)),
            Type::Maybe(inner) => self.has_copy(inner),
            Type::Param(_) => true,
            Type::Rust(one) => one.is_copy,
            ty => ty.is_plain(),
        }
    }

    /// Whether equality is reflexive, as Rust requires for Eq.
    pub fn has_eq(&self, ty: &Type) -> bool {
        self.fields_have_eq(ty, &mut Vec::new())
    }

    /// Checks Eq inside each container, stopping at recursive fields.
    fn fields_have_eq(&self, ty: &Type, seen: &mut Vec<String>) -> bool {
        let ty = ty.held();
        match ty {
            Type::List(item) | Type::Set(item) | Type::Maybe(item) => {
                self.fields_have_eq(item, seen)
            }
            Type::Tuple(parts) => parts.iter().all(|part| self.fields_have_eq(part, seen)),
            Type::Dict(key, value) => {
                self.fields_have_eq(key, seen) && self.fields_have_eq(value, seen)
            }
            Type::Param(_) => true,
            Type::Rust(_) => self.has_rust_trait(ty, "std::cmp::Eq"),

            Type::Class(..) | Type::Enum(_) => {
                let name = ty.key().unwrap_or_default();
                if is_of_project(name) {
                    return self.declared_eq.contains(name);
                }
                if self.errors.contains(name) {
                    return false;
                }

                let says = self.says(name);
                if says.hash {
                    return !matches!(ty, Type::Class(_, args) if !args.is_empty());
                }
                if says.equal && !self.declared_eq.contains(name) {
                    return false;
                }

                if let Type::Class(_, args) = ty {
                    if !args.is_empty() && says.equal {
                        return false;
                    }
                    if !args.iter().all(|arg| self.fields_have_eq(arg, seen)) {
                        return false;
                    }
                }
                if seen.iter().any(|one| one == name) {
                    return true;
                }

                seen.push(name.to_owned());
                let fields = self.parts_of_type(name);
                let can = fields.iter().all(|one| self.fields_have_eq(&one.ty, seen));
                seen.pop();
                can
            }
            _ => ty.is_key(),
        }
    }
}
