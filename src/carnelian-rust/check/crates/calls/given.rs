//! What Rust gets for each argument.

use crate::check::checker::Checker;
use crate::check::crates::traits::{shape_of, with_types};
use crate::diagnostics::Kind;
use crate::imports::{Open, Shape, Signature, BYTE_LIKE, PATH_LIKE};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::{Chosen, Type};

impl Checker {
    /// A type fixed by the receiver cannot supply a second meaning for `None`.
    pub(super) fn check_known_options(
        &mut self,
        signature: &Signature,
        known: &Chosen,
        name: &str,
        span: Span,
    ) {
        for (key, ty) in known {
            let Type::Maybe(inner) = ty else { continue };
            let needs_value = |part: &Shape| {
                let Shape::Maybe(value) = part else { return false };
                matches!(&**value, Shape::Open(n) | Shape::OpenRef(n) | Shape::OpenMut(n) if n == key)
            };
            let mut shapes =
                signature.params.iter().map(|(_, shape)| shape).chain([&signature.gives]);
            if !shapes.any(|shape| shape.has(&needs_value)) {
                continue;
            }

            let message = format!(
                "`{name}` already uses None for a missing `{key}`; it could not tell that from a present None of type {ty}"
            );
            let hint = format!("use a type without None for `{key}`");
            self.wrong_type(span, message, &hint, inner.to_string());
        }
    }

    /// What Rust gets for each parameter, once its open types are chosen. Says which of them cannot do what
    /// they have to.
    pub fn shapes_given(
        &mut self,
        signature: &Signature,
        chosen: &Chosen,
        args: &[Expr],
        name: &str,
        span: Span,
    ) -> Vec<Shape> {
        self.literal_arguments(args, signature);

        let mut given: Vec<(&str, Shape)> = Vec::new();
        for one in &signature.open {
            let Some(ty) = chosen.get(&one.name).filter(|ty| **ty != Type::Broken) else {
                continue;
            };

            self.serde_collections |= Self::uses_serde(ty, &one.traits);
            let choice = self.bound_argument(signature, one, ty, args);

            match choice {
                Ok(shape) => given.push((&one.name, shape)),
                Err(missing) => {
                    let message = format!("`{name}` takes what is {missing}, and {ty} is not");
                    self.wrong(Kind::Type, span, message);
                }
            }
        }

        // An open type is given in the way that has the traits.
        let shapes = signature.params.iter().map(|(_, shape)| match shape {
            Shape::Open(name) => {
                let known = given.iter().find(|(one, _)| one == name);
                known.map_or(shape.clone(), |(_, shape)| shape.clone())
            }

            Shape::OpenRef(name) if is_unsized(signature, name) => match chosen.get(name) {
                Some(Type::Str) => Shape::Text,
                Some(Type::Bytes) => Shape::Bytes,
                _ => with_types(shape, chosen),
            },
            shape => with_types(shape, chosen),
        });
        let shapes: Vec<_> = shapes.collect();
        for (arg, shape) in args.iter().zip(&shapes) {
            self.check_slice_storage(shape, arg);
        }
        shapes
    }

    /// A Rust slice needs adjacent values, not handles that point to those values.
    fn check_slice_storage(&mut self, shape: &Shape, arg: &Expr) {
        let shape = if let Shape::Maybe(inner) = shape { inner } else { shape };
        let (Shape::Items(target), Type::List(element)) = (shape, arg.ty.bare()) else { return };
        let behind = matches!(&**element, Type::Rust(one) if one.can_change && !one.borrows);
        if behind || target.converted() {
            let why =
                format!("a slice of {element} needs the values stored together, not {}", arg.ty);
            self.wrong_type(arg.span, why, "convert the list in Rust", "rust:".into());
        }
    }

    /// An open argument with an optional conversion to a named target.
    fn bound_argument(
        &self,
        sig: &Signature,
        one: &Open,
        ty: &Type,
        args: &[Expr],
    ) -> Result<Shape, String> {
        let [bound] = one.traits.as_slice() else { return self.shape_given(sig, one, ty) };
        let name = bound.strip_prefix("Map").unwrap_or(bound);
        let Some(target) = name.strip_prefix("Into<").and_then(|s| s.strip_suffix('>')) else {
            return self.shape_given(sig, one, ty);
        };
        if name != bound && matches!(ty, Type::Dict(k, v) if **k == Type::Str && **v == Type::Str) {
            return Ok(Shape::TextMap);
        }

        let at = sig.params.iter().position(|(_, s)| matches!(s, Shape::Open(n) if n == &one.name));
        self.converted_argument(target, ty, at.and_then(|i| args.get(i)))
    }

    /// A byte array literal has a known length before the call runs.
    pub(crate) fn literal_width(&mut self, arg: &Expr, shape: &Shape) {
        if let (Shape::Array { len, .. }, ExprKind::Bytes(value)) = (shape, &arg.kind) {
            if value.len() != *len {
                let why = format!("expected {len} bytes, got {}", value.len());
                self.wrong(Kind::Type, arg.span, why);
            }
        }
    }

    /// Checks the width of character and byte array literals.
    fn literal_arguments(&mut self, args: &[Expr], signature: &Signature) {
        for (arg, (_, shape)) in args.iter().zip(&signature.params) {
            self.literal_width(arg, shape);

            if *shape == Shape::Char
                && !matches!(&arg.kind, ExprKind::Text(t) if t.chars().count() == 1)
            {
                self.wrong_type(
                    arg.span,
                    "Rust needs one character here".to_owned(),
                    "use a one-character literal",
                    "'x'".to_owned(),
                );
            }
        }
    }

    /// An argument that the target type can be made from, including a literal static string.
    pub(in crate::check::crates::calls) fn converted_argument(
        &self,
        path: &str,
        ty: &Type,
        arg: Option<&Expr>,
    ) -> Result<Shape, String> {
        let target = Shape::Type(path.to_owned(), vec![]);
        let source = shape_of(ty);
        if source == target {
            return Ok(source);
        }
        let api = self.api(path.split("::").next().unwrap_or_default());
        let mut rules = api.into_iter().flat_map(|api| &api.impls).filter(|rule| {
            rule.of == "std::convert::From" && rule.target == target && rule.open.is_empty()
        });

        if rules.clone().any(|one| one.item.as_ref() == Some(&source)) {
            return Ok(source);
        }
        let name = path.rsplit("::").next().unwrap_or(path);
        if *ty == Type::Str && rules.any(|one| one.item == Some(Shape::Text)) {
            let written = arg.map(|a| if let ExprKind::Give(inner) = &a.kind { inner } else { a });
            if written.is_some_and(|one| matches!(one.kind, ExprKind::Text(_))) {
                return Ok(Shape::Text);
            }
            return Err(format!("a string literal or {name}"));
        }
        Err(format!("convertible to {name}"))
    }

    /// A callback that can cross threads borrows only values that are safe to share.
    pub fn check_thread_callbacks(&mut self, args: &[Expr], takes: &[Shape]) {
        for (arg, shape) in args.iter().zip(takes) {
            let Shape::Function(one) = shape else { continue };
            if !(one.bounds.send || one.bounds.sync) {
                continue;
            }
            let arg = match &arg.kind {
                ExprKind::Give(inner) => inner,
                _ => arg,
            };

            if one.bounds.is_static {
                self.crossing(arg, one.bounds);
                continue;
            }

            let ExprKind::Closure(closure) = &arg.kind else { continue };
            for capture in &closure.looks {
                if !self.has_rust_trait(&capture.ty, "std::marker::Sync") {
                    let message =
                        format!("a callback shared across threads cannot borrow {}", capture.ty);
                    self.wrong(Kind::Type, arg.span, message);
                }
            }
        }
    }

    /// A callback retained by a thread cannot carry local pointers.
    fn crossing(&mut self, arg: &Expr, bounds: crate::imports::Bounds) {
        let ExprKind::Closure(one) = &arg.kind else { return };

        for captured in &one.looks {
            let Some(var) = captured.root() else { continue };

            if bounds.kind == crate::imports::CallKind::FnOnce
                && (captured.ty.is_container() || matches!(captured.ty, Type::Class(..)))
            {
                self.send_container(captured, arg.span);
                continue;
            }

            if bounds.kind == crate::imports::CallKind::FnOnce
                && matches!(captured.ty, Type::Rust(_))
            {
                let ty = &captured.ty;
                if self.has_rust_trait(ty, "'static")
                    && (!bounds.send || self.has_rust_trait(ty, "std::marker::Send"))
                    && (!bounds.sync || self.has_rust_trait(ty, "std::marker::Sync"))
                {
                    continue;
                }
            }

            if !across(&captured.ty) {
                let name = &self.vars[var].name;
                let why = format!(
                    "`{name}` holds a pointer local to this thread; capture its data instead"
                );
                self.wrong(Kind::Type, captured.span, why);
            }
        }
    }

    /// How a value of the type `ty` is given for an open type, or what it is not.
    fn shape_given(&self, signature: &Signature, one: &Open, ty: &Type) -> Result<Shape, String> {
        let is_it = |shape: &Shape| matches!(shape, Shape::Open(name) if *name == one.name);
        let missing = one.traits.iter().find(|of| !self.has_rust_trait(ty, of));

        // What only looks at a value cannot be in the type of the result.
        let is_param = signature.params.iter().any(|(_, shape)| is_it(shape));
        let shape = match is_param && !(missing.is_some() && signature.gives.has(&is_it)) {
            true => self.given_as(ty, &one.traits),
            false => missing.is_none().then(|| shape_of(ty)),
        };

        let is_path = one.traits.iter().any(|of| of == PATH_LIKE);
        let is_bytes = one.traits.iter().any(|of| of == BYTE_LIKE);
        match shape {
            Some(Shape::OwnText) if is_path || is_bytes => Ok(Shape::Text),
            Some(Shape::OwnBytes) if is_bytes => Ok(Shape::Bytes),
            Some(Shape::Type(path, args)) if is_path => Ok(Shape::TypeRef(path, args)),
            Some(shape) => Ok(shape),

            None if is_path => Err("a path".to_owned()),
            None if is_bytes => Err("str or bytes".to_owned()),
            None => {
                let missing = missing.map(String::as_str).unwrap_or_default();
                Err(missing.rsplit("::").next().unwrap_or_default().to_owned())
            }
        }
    }
}

/// Captures with no local pointer in them.
fn across(ty: &Type) -> bool {
    match ty {
        Type::Tuple(parts) => parts.iter().all(across),
        Type::Maybe(inner) => across(inner),
        Type::List(_)
        | Type::Set(_)
        | Type::Dict(..)
        | Type::Rust(_)
        | Type::Class(..)
        | Type::Any(..)
        | Type::Function(_) => false,
        _ => true,
    }
}

/// Whether an open type may be one like `str`, of which there are only references.
fn is_unsized(signature: &Signature, name: &str) -> bool {
    let mut open = signature.open.iter().filter(|one| one.name == name);
    open.any(|one| one.traits.iter().any(|of| of == "?Sized"))
}
