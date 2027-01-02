//! Types of crates, and where their values can be.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Callable, Item, RustType, Shape};
use crate::program::{Expr, RustCall, RustName};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{is_of_project, Chosen, Foreign, Type};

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

    /// Whether a foreign value dereferences to bytes rather than a named container.
    pub fn byte_slice(&self, ty: &Type) -> bool {
        let Some((rule, _)) = self.rule_for(ty, "std::ops::Deref", super::traits::DEEP) else {
            return false;
        };
        rule.item == Some(Shape::Bytes)
    }

    /// A byte buffer that Rust can change through a slice of its initialized data.
    pub(super) fn writable_bytes(&self) -> Option<Type> {
        let ty = self.rust_type("bytes::BytesMut", vec![])?;
        (self.byte_slice(&ty) && self.has_rust_trait(&ty, "std::ops::DerefMut")).then_some(ty)
    }

    /// A trait in a dependency may be recorded by its definition instead of its public path.
    pub(super) fn trait_path<'a>(&'a self, path: &'a str) -> &'a str {
        let Some((name, _)) = path.split_once("::") else { return path };
        self.api(name).and_then(|api| api.known_as.get(path)).map_or(path, String::as_str)
    }

    /// A discarded borrow with no storable type can run for its effect alone.
    pub(super) fn discard_borrowed_result(&self, sig: &mut crate::imports::Signature, at: Span) {
        if self.discarded != Some(at) || sig.is_async || sig.raises.is_some() || !sig.lends_itself {
            return;
        }
        if sig.must_use.is_some() || !sig.generics.is_empty() {
            return;
        }

        let disposable = match &sig.gives {
            Shape::Type(path, args) => {
                args.iter().any(|a| matches!(a, Shape::OpenRef(_)))
                    && self.type_at(path).is_some_and(|owner| owner.must_use.is_none())
            }
            Shape::Items(_) => true,
            _ => false,
        };
        if disposable {
            sig.gives = Shape::Nothing;
        }
    }

    /// A borrowed slice copied into a list needs independently storable elements.
    pub(super) fn check_snapshot(&mut self, shape: &Shape, ty: &Type, span: Span) {
        let (Shape::Items(_), Type::List(item)) = (shape, ty) else { return };
        let compatible = match item.as_ref() {
            Type::Bool | Type::Int | Type::Float | Type::Str | Type::Bytes => true,
            Type::Rust(one) => one.is_clone && !one.can_change && !one.borrows,
            _ => false,
        };
        if !compatible {
            let message = format!("this borrowed slice cannot give a list of {item}");
            self.wrong_type(span, message, "return owned elements from", "rust:".into());
        }
    }

    /// The values that may be discarded explicitly and the orderings of atomic operations.
    pub(super) fn check_effects(&mut self, call: &RustCall, span: Span, result: &Type) {
        if matches!(&call.name, RustName::Path(p) if p == "std::mem::drop") {
            let Some(arg) = call.args.first() else { return };
            if !self.has_copy(&arg.ty) && !call.drops_resource() {
                let message = "`drop` needs one Rust value it can take, not a shared object";
                let wrong = Diagnostic::new(Kind::Type, arg.span, message);
                self.found.push(wrong.or("take out the resource first", "drop(resource)"));
            }
            return;
        }

        self.check_borrowed_receiver(call);
        self.check_transfers(call, span.end);
        for (shape, arg) in call.takes.iter().zip(&call.args) {
            if matches!(shape, Shape::OpenMut(_)) && !arg.ty.can_change() && arg.ty != Type::Broken
            {
                let why = format!(
                    "`{}` needs writable storage, and {} is immutable",
                    call.written(),
                    arg.ty
                );
                self.wrong_type(
                    arg.span,
                    why,
                    "supply a mutable buffer",
                    "BytesMut.with_capacity(8)".into(),
                );
            }
        }

        let ends_here = call.is_async
            && call.receiver == Some(crate::imports::Receiver::Looks)
            && call.borrows == [0]
            && (self.discarded == Some(span)
                || self.walked_call == Some(span) && self.item_shape(result).is_some());
        if call.is_async
            && !ends_here
            && (!call.borrows.is_empty() || call.gives.has(&Shape::is_reference))
        {
            let message = "the result of this wait may keep its inputs borrowed during cleanup";
            if let Some(input) = call.of.as_ref().or_else(|| call.args.first()) {
                self.wrong_type(
                    input.span,
                    message.into(),
                    "return an owned result from",
                    "rust:".into(),
                );
            }
        }

        let Some((at, invalid)) = call.ordering() else { return };
        let Some(order) = call.named_order(at) else { return };
        if invalid.contains(&order) {
            let message = format!("`{}` cannot use the `{order}` ordering", call.written());
            let hint = Diagnostic::new(Kind::Type, call.args[at].span, message);
            self.found.push(hint.or("use a valid ordering", "Ordering.SeqCst"));
        }
    }

    /// A concrete error whose type can be retained in a local handler or reported directly.
    pub(super) fn local_error(&self, path: &str, args: &[Shape], known: &Chosen) -> bool {
        if args.is_empty() {
            return false;
        }
        let name = self.name_of(path);
        let local = self.rescues.is_empty()
            && self.generic_error(&name)
            && self.catching_site(&name).is_some();
        if !local && !self.stops_here() {
            return false;
        }
        let shape = Shape::Type(path.to_owned(), args.to_vec());
        let Some(ty) = self.type_of_shape(&shape, known) else { return false };

        ty.foreign_in(|one| one.borrows).is_none() && self.has_rust_trait(&ty, "std::error::Error")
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
        let path = if path == "axum::response::Response" {
            if written.args.is_empty() {
                if let Some(body) = self.rust_type("axum::body::Body", Vec::new()) {
                    return self
                        .rust_type("axum::http::Response", vec![body])
                        .unwrap_or(Type::Broken);
                }
            }
            "axum::http::Response"
        } else {
            path
        };

        let open = self.type_at(path).map(|one| one.open.clone()).unwrap_or_default();
        let (name, span) = (&written.name.text, written.name.span);
        let defaults = self.type_at(path).map_or(0, |ty| ty.unit_defaults);
        let n = written.args.len();

        if n > open.len() || n + defaults < open.len() {
            let names = vec!["int"; open.len()].join(", ");
            match open.is_empty() {
                _ if n > open.len() && self.type_at(path).is_some_and(|ty| ty.has_defaults) => {
                    let message =
                        format!("`{name}` only supports the crate's default trailing types");
                    self.wrong(Kind::Type, span, message);
                }

                true => self.wrong(Kind::Type, span, format!("`{name}` has no type in brackets")),
                false => {
                    let message = format!("`{name}` says what it is made for");
                    self.wrong_type(span, message, "in brackets", format!("{name}[{names}]"));
                }
            }

            return Type::Broken;
        }

        let mut args: Vec<Type> = written.args.iter().map(|arg| self.type_of(arg)).collect();
        args.resize(open.len(), Type::None);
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
        if !is_source && self.must_iterate(&value) {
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
