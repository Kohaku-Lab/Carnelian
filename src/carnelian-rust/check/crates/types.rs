//! Types of crates, and where their values can be.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Callable, Item, RustType};
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{is_of_project, Foreign, Type};

impl Checker {
    /// What is known about something of a crate, by its path.
    fn item_at(&self, path: &str) -> Option<&Item> {
        self.api(path.split("::").next()?)?.items.get(path)
    }

    /// The type of a crate with this path.
    pub fn type_at(&self, path: &str) -> Option<&RustType> {
        match self.item_at(path)? {
            Item::Type(one) => Some(one),
            _ => None,
        }
    }

    /// Whether an enum declares this variant, even when its fields cannot be represented.
    pub fn rust_variant(&self, path: &str, name: &str) -> bool {
        let Some(ty) = self.type_at(path) else { return false };
        ty.unavailable.contains_key(name)
            || matches!(&ty.data, Some(crate::imports::Data::Variants(all)) if all.iter().any(|(n, _)| n == name))
    }

    /// Whether matching the enum must also account for unknown or unsupported variants.
    pub fn needs_fallback(&self, path: &str) -> bool {
        let Some(ty) = self.type_at(path) else { return false };
        let known = self.variants.get(path).map_or(0, Vec::len);
        ty.non_exhaustive
            || !ty.unavailable.is_empty()
            || matches!(&ty.data, Some(crate::imports::Data::Variants(all)) if all.len() > known)
    }

    /// Whether it is data that the Rust of the project itself declares.
    pub fn is_own_data(&self, ty: &Type) -> bool {
        ty.bare().key().is_some_and(is_of_project)
    }

    /// The functions of the trait with this path.
    pub fn trait_at(&self, path: &str) -> Option<&BTreeMap<String, Callable>> {
        Some(&self.rust_trait(path)?.functions)
    }

    /// The contract of a trait imported from Rust.
    pub fn rust_trait(&self, path: &str) -> Option<&crate::imports::RustTrait> {
        match self.item_at(path)? {
            Item::Trait(one) => Some(one),
            _ => None,
        }
    }

    /// The type of a crate as a program writes it, with the types in its brackets.
    pub fn written_rust(&mut self, path: &str, written: &tree::TypeName) -> Type {
        let open = self.type_at(path).map(|one| one.open.clone()).unwrap_or_default();
        let (name, span) = (&written.name.text, written.name.span);
        if open.len() != written.args.len() {
            let names = vec!["int"; open.len()].join(", ");
            match open.is_empty() {
                true => self.wrong(Kind::Type, span, format!("`{name}` has no type in brackets")),
                false => {
                    let message = format!("`{name}` says what it is made for");
                    self.wrong_type(span, message, "in brackets", format!("{name}[{names}]"));
                }
            }

            return Type::Broken;
        }

        let args: Vec<Type> = written.args.iter().map(|arg| self.type_of(arg)).collect();
        for (ty, arg) in args.iter().zip(&written.args) {
            self.can_leave(ty, arg.name.span);
        }
        self.rust_type(path, args).unwrap_or(Type::Broken)
    }

    /// Checks that whoever gets values of type `ty`, which is written there, can keep them.
    pub fn can_keep(&mut self, ty: &Type, span: Span) {
        if let Some(one) = ty.foreign_in(Foreign::stays) {
            let message = format!("{}, and nobody else can keep it", why_it_stays(one));
            self.wrong(Kind::Type, span, message);
        }
    }

    /// Checks that a class can have a field of type `ty`.
    pub fn can_be_field(&mut self, ty: &Type, span: Span) {
        let is_shown = |one: &Foreign| {
            self.has_rust_trait(&Type::Rust(Box::new(one.clone())), "std::fmt::Debug")
        };
        if let Some(one) = ty.foreign_in(|_| true).filter(|one| one.stays() || !is_shown(one)) {
            let message = format!("{}, so a class cannot hold it", why_it_stays(one));
            let write = format!("def f(it: {}):", one.name());
            self.wrong_type(span, message, "give it to the functions that need it", write);
        }
    }

    /// The value, unless it is something of a crate that cannot be where it stands. Only what is
    /// gone through may be an iterator, and `is_source` says that this is.
    pub fn in_its_place(&mut self, value: Expr, written: &tree::Expr, is_source: bool) -> Expr {
        let span = value.span;
        if !is_source && self.item_shape(&value.ty).is_some() {
            let message = format!("a `{}` is only gone through, and once", value.ty);
            let write = format!("for one in {}:", write_value(written));
            self.wrong_type(span, message, "go through it", write);
            return self.broken_at(span);
        }

        let is_many = matches!(value.ty.bare(), Type::List(_) | Type::Dict(..));
        let Some(one) = value.ty.foreign_in(Foreign::stays).filter(|_| is_many) else {
            return value;
        };
        let message = format!("{}, and cannot be kept in a list or a dict", why_it_stays(one));
        let wrong = Diagnostic::new(Kind::Type, span, message);
        self.found.push(wrong.or("keep what you need of each", "[one.... for one in ...]"));
        self.broken_at(span)
    }
}

/// Why nothing else can keep a value of this type.
fn why_it_stays(one: &Foreign) -> String {
    let name = one.name();
    match (one.borrows, one.is_clone) {
        (true, _) => format!("a `{name}` looks into something else"),
        (_, false) => format!("a `{name}` cannot be copied"),
        _ => format!("a `{name}` cannot be written out"),
    }
}
