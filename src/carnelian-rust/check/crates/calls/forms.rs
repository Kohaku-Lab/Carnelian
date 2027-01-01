//! Choosing among functions defined on concrete forms of a crate type.

use crate::check::checker::Checker;
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::shape_of;
use crate::imports::{Callable, Closure, Shape, Signature};
use crate::program::RustName;
use crate::syntax::tree::ExprKind;
use crate::types::{Chosen, Foreign, Type};

/// A callback's argument and result shapes in Rust.
pub(in crate::check::crates) fn function_shape(one: &crate::types::Signature) -> Shape {
    Shape::Function(Box::new(Closure {
        bounds: Default::default(),
        takes: one.takes.iter().map(|one| shape_of(&one.ty)).collect(),
        gives: shape_of(&one.gives),
        raises: None,
    }))
}

impl Checker {
    /// The nominal type with borrowed type arguments preserved.
    pub(in crate::check::crates) fn concrete_type(
        &self,
        path: &str,
        args: &[Shape],
        chosen: &Chosen,
    ) -> Option<Type> {
        let types = args.iter().map(|s| self.rust_argument(s, chosen));
        self.rust_type(path, types.collect::<Option<_>>()?)
    }

    /// A type argument that must preserve its original Rust representation.
    fn rust_argument(&self, shape: &Shape, known: &Chosen) -> Option<Type> {
        let path = match shape {
            Shape::Bytes => "&[u8]",
            Shape::Text => "&str",
            _ => return self.type_of_shape(shape, known),
        };
        Some(Type::Rust(Box::new(Foreign {
            path: path.into(),
            borrows: true,
            is_copy: true,
            is_clone: true,
            ..Foreign::default()
        })))
    }

    /// The signature and owner arguments selected by the receiver, inputs and expected result.
    pub(super) fn select_form(
        &self,
        called: &mut Called,
        ordinary: &Callable,
        written: Written,
    ) -> Callable {
        let (owner, name) = match (&called.path, &called.of) {
            (RustName::OfType(path, _, name), _) => (path, name),
            (RustName::Method(name), Some(of)) => match of.ty.foreign() {
                Some(ty) => (&ty.path, name),
                None => return ordinary.clone(),
            },
            _ => return ordinary.clone(),
        };

        let Some(ty) = self.type_at(owner) else { return ordinary.clone() };
        if let (Ok(sig), None) = (ordinary, written.brackets) {
            self.result_defaults(sig, &mut called.known, written.wanted);
        }

        let Some(forms) = ty.forms.get(name) else { return ordinary.clone() };
        let mut fitting = forms.iter().filter_map(|(args, sig)| {
            let concrete = args.iter().map(|arg| {
                let ty = self.rust_argument(arg, &Chosen::new())?;
                (shape_of(&ty) == *arg).then_some(ty)
            });
            let types = concrete.collect::<Option<Vec<_>>>()?;

            let known: Chosen = ty.open.iter().cloned().zip(types).collect();
            if called.known.iter().any(|(n, t)| known.get(n) != Some(t)) {
                return None;
            }
            let fits = forms.len() == 1 || self.fits_call(sig, written);
            fits.then_some((known, sig))
        });

        let Some((known, signature)) = fitting.next() else {
            return Err(format!("no implementation of `{name}` matches this type"));
        };
        if fitting.next().is_some() {
            return Err(format!("more than one `{name}` fits; write the result type"));
        }
        called.known = known;
        Ok(signature.clone())
    }

    /// Open result parameters which default to unit when no argument specifies them.
    fn result_defaults(&self, sig: &Signature, known: &mut Chosen, wanted: Option<&Type>) {
        let Shape::Type(path, parts) = &sig.gives else { return };
        let Some(owner) = self.type_at(path) else { return };
        let result = wanted.and_then(Type::foreign).filter(|ty| ty.path == *path);

        for (i, shape) in parts.iter().enumerate().rev().take(owner.unit_defaults) {
            let Shape::Open(param) = shape else { continue };
            if sig.params.iter().any(|(_, ty)| ty.has(&|part| part == shape)) {
                continue;
            }
            let value = result.and_then(|ty| ty.args.get(i)).cloned().unwrap_or(Type::None);
            known.entry(param.clone()).or_insert(value);
        }
    }

    /// Whether the already known types in a call agree with this alternative.
    fn fits_call(&self, sig: &Signature, call: Written) -> bool {
        if sig.params.len() != call.args.len() {
            return false;
        }
        let fits = |shape: &Shape, ty: &Type| {
            let actual = self.type_of_shape(shape, &Chosen::new());
            actual.is_some_and(|one| one == *ty || one.has(&|ty| matches!(ty, Type::Param(_))))
        };
        if call.wanted.is_some_and(|ty| !fits(&sig.gives, ty)) {
            return false;
        }

        sig.params.iter().zip(call.args).all(|((_, param), arg)| {
            let ty = match &arg.value.kind {
                ExprKind::Int(_) => Type::Int,
                ExprKind::Float(_) => Type::Float,
                ExprKind::Bool(_) => Type::Bool,
                ExprKind::Text(_) => Type::Str,
                ExprKind::Bytes(_) => Type::Bytes,

                ExprKind::Name(n) => match self.meaning(n) {
                    Some(binding) => binding.place.ty.clone(),
                    None => return true,
                },
                _ => return true,
            };
            fits(param, &ty)
        })
    }
}
