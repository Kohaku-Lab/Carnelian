//! What Rust gets for each argument.

use crate::check::checker::Checker;
use crate::check::crates::traits::{shape_of, with_types};
use crate::diagnostics::Kind;
use crate::imports::{Open, Shape, Signature, BYTE_LIKE, PATH_LIKE};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::{Chosen, Type};

impl Checker {
    /// What Rust gets for each parameter, once its open types are chosen. Says which of them cannot do what
    /// they have to.
    pub fn shapes_given(
        &mut self,
        signature: &Signature,
        chosen: &Chosen,
        name: &str,
        span: Span,
    ) -> Vec<Shape> {
        let mut given: Vec<(&str, Shape)> = Vec::new();
        for one in &signature.open {
            let Some(ty) = chosen.get(&one.name).filter(|ty| **ty != Type::Broken) else {
                continue;
            };

            match self.shape_given(signature, one, ty) {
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

            Shape::OpenRef(name)
                if chosen.get(name) == Some(&Type::Str) && is_unsized(signature, name) =>
            {
                Shape::Text
            }
            shape => with_types(shape, chosen),
        });
        shapes.collect()
    }

    /// A callback that can cross threads borrows only values that are safe to share.
    pub fn check_thread_callbacks(&mut self, args: &[Expr], takes: &[Shape]) {
        for (arg, shape) in args.iter().zip(takes) {
            let Shape::Function(one) = shape else { continue };
            if one.bounds.is_static || !(one.bounds.send || one.bounds.sync) {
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

/// Whether an open type may be one like `str`, of which there are only references.
fn is_unsized(signature: &Signature, name: &str) -> bool {
    let mut open = signature.open.iter().filter(|one| one.name == name);
    open.any(|one| one.traits.iter().any(|of| of == "?Sized"))
}
