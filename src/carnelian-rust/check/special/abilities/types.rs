//! What a type can do because of its methods and of what it holds.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::check::checker::Checker;
use crate::check::crates::Taken;
use crate::check::nearest::nearest;
use crate::diagnostics::Kind;
use crate::program::{Comparison, Says};
use crate::syntax::tree::{Class, Name};
use crate::types::builtins::ERRORS;
use crate::types::{short, Type};

/// What Rust can derive by itself.
const DERIVES: [&str; 7] = ["Copy", "Default", "Eq", "Hash", "Ord", "PartialOrd", "Clone"];

impl Checker {
    /// Whether two values of a type can be compared.
    pub fn has_equal(&self, ty: &Type) -> bool {
        self.is_comparable(ty, &mut Vec::new())
    }

    /// The bound that lets two of a type be compared, where an open type in it has none.
    pub fn bound_for(&self, op: Comparison, ty: &Type) -> Option<String> {
        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        if !is_equality && ty.has(&|part| matches!(part, Type::Class(..))) {
            return None;
        }

        let bound = if is_equality { "Equal" } else { "Ordered" };
        let missing = RefCell::new(None);
        ty.has(&|part| match part {
            Type::Param(one) if !(if is_equality { one.can.equal } else { one.can.order }) => {
                missing.borrow_mut().get_or_insert_with(|| format!("[{}: {bound}]", one.name));
                true
            }
            _ => false,
        });
        missing.into_inner()
    }

    /// Whether two of a class can be compared once its open types are chosen. Rust asks for that by itself.
    pub fn has_equal_when_chosen(&self, name: &str) -> bool {
        let own = match self.own_type(name) {
            Type::Class(name, open) => Type::Class(name, vec![Type::Int; open.len()]),
            ty => ty,
        };
        self.has_equal(&own)
    }

    /// The same, where the types in `seen` are looked into already.
    fn is_comparable(&self, ty: &Type, seen: &mut Vec<String>) -> bool {
        let ty = ty.held();
        match ty {
            Type::Param(one) => one.can.equal,
            Type::Function(_) => false,
            Type::Rust(_) => {
                self.has_rust_trait(ty, "std::cmp::PartialEq")
                    || self.has_rust_trait(ty, "std::cmp::Eq")
            }
            Type::Any(name) => self.says(name).equal,

            Type::List(item) | Type::Set(item) | Type::Maybe(item) => {
                self.is_comparable(item, seen)
            }
            Type::Dict(key, value) => {
                self.is_comparable(key, seen) && self.is_comparable(value, seen)
            }
            Type::Tuple(parts) => parts.iter().all(|part| self.is_comparable(part, seen)),

            Type::Class(..) | Type::Enum(_) => {
                let name = ty.key().unwrap_or_default().to_owned();
                let apart = told_apart(ty);
                if seen.contains(&apart) || self.says(&name).equal {
                    return true;
                }

                if self.errors.contains(&name) {
                    return false;
                }
                seen.push(apart);

                let fields = self.heads.get(&name).into_iter().flat_map(|head| &head.params);
                let heads = self.variants.get(&name).into_iter().flatten();
                let parts = heads.flat_map(|(_, head)| &head.params);
                let mut all = fields.chain(parts).map(|one| self.inside(ty, &one.ty));
                let equal = all.all(|one| self.is_comparable(&one, seen));
                seen.pop();
                equal
            }

            _ => true,
        }
    }

    /// Whether values of a type can be put in order by a collection or an `Ordered` function.
    pub fn has_order(&self, ty: &Type) -> bool {
        let ty = ty.held();
        match ty {
            Type::Class(name, open) => {
                open.is_empty() && self.says(name).less && self.has_equal(ty)
            }
            Type::Enum(one) => self.says(&one.name).less && self.has_equal(ty),
            Type::Rust(_) => self.has_rust_trait(ty, "std::cmp::Ord"),
            Type::List(item) => self.has_order(item),
            Type::Tuple(parts) => parts.iter().all(|part| self.has_order(part)),
            ty => ty.has_order(),
        }
    }

    /// Whether `<` works between two of a type.
    pub fn can_be_ordered(&self, ty: &Type) -> bool {
        match ty.held() {
            Type::Rust(_) => {
                self.has_rust_trait(ty.held(), "std::cmp::PartialOrd") || self.has_order(ty)
            }
            ty => self.has_order(ty),
        }
    }

    /// What a type says itself.
    pub fn says(&self, name: &str) -> Says {
        let has = |method: &str| self.methods.contains_key(&(name.to_owned(), method.to_owned()));
        let (equal, hash, less) = (has("__eq__"), has("__hash__"), has("__lt__"));
        let (text, repr) = (has("__str__"), has("__repr__"));
        Says { equal, hash, less, at_most: has("__le__"), text, repr, named: false }
    }

    /// The paths in Rust of what stands in `@derive(...)`.
    pub fn derived(&mut self, written: &[Name]) -> Vec<String> {
        let mut paths = Vec::new();

        for one in written {
            match self.taken.get(&one.text) {
                Some(Taken::Derive(path) | Taken::Trait(path)) => {
                    if self.derive_origin(path).is_some() {
                        paths.push(path.clone());
                    } else {
                        self.no_derive(one, path.clone());
                    }
                }

                _ if DERIVES.contains(&one.text.as_str()) => paths.push(one.text.clone()),
                _ if nearest(&one.text, DERIVES.into_iter()).is_some() => {
                    let message = format!("Rust has no `{}` to derive", one.text);
                    self.unknown(one.span, message, &one.text, DERIVES.into_iter());
                }
                _ => {
                    let message = format!("nothing says what `{}` is", one.text);
                    let write = format!("from rust.some_crate import {}", one.text);
                    self.wrong_type(one.span, message, "take it from its crate", write);
                }
            }
        }

        paths
    }

    /// The derive macro exported under this path, if rustdoc lists one.
    pub fn derive_origin(&self, path: &str) -> Option<&str> {
        let (library, _) = path.split_once("::")?;
        self.api(library)?.derives.get(path).map(String::as_str)
    }

    /// Tells the caller how to enable an optional derive.
    fn no_derive(&mut self, one: &Name, path: String) {
        match path.as_str() {
            "serde::Serialize" | "serde::Deserialize" | "clap::Parser" | "clap::ValueEnum"
            | "clap::Args" | "clap::Subcommand" => {
                let (library, _) = path.split_once("::").unwrap();
                let command = format!("cargo add {library} --features derive");
                let why = format!("`{path}` needs the `derive` feature");
                self.wrong_type(one.span, why, "enable it", command);
            }
            _ => self.wrong(Kind::Type, one.span, format!("`{path}` is not a derive macro")),
        }
    }

    /// The trait of another file for each method that a type has by it.
    pub fn brought(&self) -> BTreeMap<(String, String), String> {
        let mut found = BTreeMap::new();
        for (key, head) in &self.methods {
            if let Some(path) = &head.rust_contract {
                found.insert(key.clone(), path.clone());
            }
        }

        for (of, kept) in &self.kept {
            for one in kept.iter().filter(|one| one.contains("::")) {
                let methods = self.methods.keys().filter(|(of, _)| of == one);
                found.extend(methods.map(|(_, name)| ((of.clone(), name.clone()), one.clone())));
            }
        }
        found
    }

    /// Checks that a class with open types, an error and a struct ask for nothing that they cannot have.
    pub fn is_simple_enough(&mut self, one: &Class) {
        self.is_of_near(one);
        self.only_holds(one);

        let (name, span) = (&one.name.text, one.name.span);
        let is_error = self.errors.contains(name);

        if !one.generics.is_empty() && !(one.bases.is_empty() && one.added.is_empty()) {
            let message = format!("`{name}` leaves a type open, and is a kind of nothing so far");
            self.wrong_type(span, message, "write it alone", format!("class {name}[...]:"));
        }
        if let (true, Some(_)) = (is_error, &one.maker) {
            let message = "an error is made of its fields, and has no `__init__`";
            self.wrong(Kind::Type, span, message);
        }

        let known = one.bases.iter().find(|base| ERRORS.contains(&base.name.text.as_str()));
        if let Some(base) = known {
            let message =
                format!("`{}` has no fields that another error could have", base.name.text);
            let write = format!("class {name}(Exception):");
            self.wrong_type(base.name.span, message, "raise yours in its place", write);
        }

        let above = self.parents.get(name);
        if is_error && above.is_some_and(|above| !self.errors.contains(above)) {
            let message = "an error takes its fields from one error class";
            self.wrong(Kind::Type, span, message);
        }

        let above = self.parents.get(name).filter(|above| self.errors.contains(*above));
        let hidden = above.filter(|above| !self.pythons.contains(*above));
        if let (true, Some(above)) = (self.pythons.contains(name), hidden) {
            let above = short(above).to_owned();
            let message = format!("Python needs `{above}`, too, which `{name}` is a kind of");
            self.wrong_type(span, message, "let it have both", format!("export {above} to python"));
        }

        if !is_error && self.parents.contains_key(name) && self.pythons.contains(name) {
            let message =
                format!("Python does not get `{name}` so far, which is a kind of another");
            self.wrong(Kind::Type, span, message);
        }
    }

    /// Checks that the class above is a Carnelian class, not a Rust struct from a project module.
    fn is_of_near(&mut self, one: &Class) {
        let above = one.bases.iter().filter(|base| self.is_a_class(base));
        let far = above.map(|base| base.name.clone()).find(|name| {
            let full = self.full(&name.text);
            let foreign = full.contains("::") && !self.blueprints.contains_key(&full);
            foreign && crate::types::builtins::family(&full).is_none()
        });

        if let Some(far) = far {
            let message = format!("`{}` is of Rust, and nothing here is a kind of it", far.text);
            self.wrong_type(
                far.span,
                message,
                "have one, and call it",
                format!("{}: {}", far.text.to_lowercase(), far.text),
            );
        }
    }

    /// Checks that a struct has nothing but fields, unless `implement` adds it.
    fn only_holds(&mut self, one: &Class) {
        let name = &one.name.text;
        if let (true, Some(base)) = (one.is_struct, one.bases.first()) {
            let message = "a struct only holds things".to_owned();
            let write = format!("implement {} for {name}:", base.name.text);
            self.wrong_type(base.name.span, message, "give it the trait below", write);
        }

        if let (true, Some(method)) =
            (one.is_struct, one.methods.iter().find(|one| one.contract.is_none() && !one.is_added))
        {
            let message = "a struct only holds things".to_owned();
            let write = format!("implement {name}:");
            self.wrong_type(method.name.span, message, "add what it does below", write);
        }
    }
}

/// The name of a class or an enum, with what decides what each of its type arguments can do: the open types in it, the
/// functions and the types of crates. There are only so many of these, however often a class leads back to itself.
pub fn told_apart(ty: &Type) -> String {
    let name = ty.key().unwrap_or_default();
    let Type::Class(_, args) = ty else { return name.to_owned() };

    let parts = args.iter().map(|ty| {
        let names = RefCell::new(BTreeSet::new());
        ty.has(&|part| {
            if matches!(part, Type::Param(_) | Type::Function(_) | Type::Rust(_)) {
                names.borrow_mut().insert(part.to_string());
            }
            false
        });
        names.into_inner().into_iter().collect::<Vec<_>>().join(" ")
    });
    format!("{name}[{}]", parts.collect::<Vec<_>>().join(", "))
}
