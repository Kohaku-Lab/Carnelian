//! Fields of values from crates.

use crate::check::checker::Checker;
use crate::check::crates::calls::Called;
use crate::check::crates::Written;
use crate::diagnostics::Kind;
use crate::imports::{Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Type};

impl Checker {
    /// A public unit struct is both its type and the single value of that type.
    pub fn unit_value(
        &mut self,
        name: &str,
        span: crate::source::Span,
    ) -> Option<(ExprKind, Type)> {
        let path = self.taken_type(name)?;
        if !self.type_at(path)?.is_unit || self.names.contains_key(name) {
            return None;
        }
        let gives = Shape::Type(path.to_owned(), vec![]);
        let path = RustName::Constant(path.to_owned());
        let called = Called { path, name, of: None, known: Chosen::new() };
        let whole = tree::Expr { kind: tree::ExprKind::Name(name.to_owned()), span };
        Some(self.member_value(called, gives, &whole))
    }

    /// A unit struct uses its value for methods and its type for associated functions.
    pub fn unit_receiver(&self, path: &str, name: &str) -> bool {
        let Some(owner) = self.type_at(path).filter(|one| one.is_unit) else { return false };
        owner.functions.get(name).is_none_or(|sig| sig.as_ref().is_ok_and(Signature::is_method))
    }

    /// Construction of a tuple struct or a correction for a unit struct.
    pub(super) fn construct(
        &mut self,
        path: &str,
        name: &str,
        written: Written,
    ) -> Option<(ExprKind, Type)> {
        let owner = self.type_at(path)?;
        if owner.is_unit {
            let message = format!("`{name}` is a value, not a function");
            self.wrong_type(written.call.span, message, "omit the parentheses", name.to_owned());
            return Some(self.broken());
        }
        let sig = owner.tuple.as_deref()?.clone();
        let path = RustName::Tuple(path.to_owned());
        let called = Called { path, name, of: None, known: Chosen::new() };
        Some(self.call_rust(called, &Ok(sig), written))
    }

    /// The type parameters stored as objects in public fields.
    pub fn stored_fields(&self, path: &str, args: &[Type]) -> Vec<usize> {
        let Some(owner) = self.type_at(path) else { return Vec::new() };
        let Some(sig) = &owner.tuple else { return Vec::new() };
        let stored = |(at, (name, ty)): (usize, (&String, &Type))| {
            let holds = sig.params.iter().any(|(_, s)| matches!(s, Shape::Open(n) if n == name));
            (holds && ty.can_change()).then_some(at)
        };
        owner.open.iter().zip(args).enumerate().filter_map(stored).collect()
    }

    /// The constructor leaves values stored by an open field in their ordinary representation.
    pub(super) fn tuple_inputs(
        &self,
        ty: &Type,
        sig: &Signature,
        call: &mut crate::program::RustCall,
    ) {
        if matches!(&call.name, RustName::Method(method) if method=="with_state") {
            if let Some(receiver) = call.of.as_ref().and_then(|of| of.ty.foreign()) {
                if let ("axum::Router", [Type::Class(name, _)], [target]) =
                    (receiver.path.as_str(), receiver.args.as_slice(), call.takes.as_mut_slice())
                {
                    *target = Shape::Type(name.path.clone(), Vec::new());
                }
            }
        }

        if !matches!(call.name, RustName::Tuple(_)) {
            return;
        }
        let Type::Rust(one) = ty else { return };
        let Some(owner) = self.type_at(&one.path) else { return };
        call.types.clear();

        for (shape, (_, field)) in call.takes.iter_mut().zip(&sig.params) {
            let Shape::Open(name) = field else { continue };
            if one.stored.iter().any(|at| owner.open.get(*at) == Some(name)) {
                *shape = field.clone();
            }
        }
    }

    /// Concrete field types of a public Rust tuple struct.
    pub fn tuple_fields(&self, ty: &Type) -> Option<Vec<Type>> {
        let Type::Rust(of) = ty else { return None };
        let owner = self.type_at(&of.path)?;
        let sig = owner.tuple.as_ref()?;
        let known = owner.open.iter().cloned().zip(of.args.iter().cloned()).collect();
        let field = |(_, shape): &(String, Shape)| match shape {
            Shape::Int(size) if size != "i64" => {
                Some(Type::Sized(crate::types::Size::named(size)?))
            }
            _ => self.type_of_shape(shape, &known),
        };
        sig.params.iter().map(field).collect()
    }

    /// A tuple struct with accessible fields always uses positional subscripts.
    pub fn has_positional_fields(&self, path: &str) -> bool {
        self.type_at(path).is_some_and(|one| one.fields.keys().any(|k| k.parse::<usize>().is_ok()))
    }

    /// A publicly readable borrowed field at a constant position.
    pub fn read_position(&mut self, of: Expr, at: &tree::Expr) -> (ExprKind, Type) {
        if let tree::ExprKind::Int(index) = &at.kind {
            if let Some(shape) = self.rust_field(&of.ty, index) {
                let name = tree::Name { text: index.clone(), span: at.span };
                return self.read_field(of, &name, shape, at);
            }
        }

        let why = format!("{} needs the literal number of a public tuple field", of.ty);
        self.wrong(Kind::Type, at.span, why);
        self.broken()
    }

    /// What a field of a crate's type holds, if everybody can read it.
    pub fn rust_field(&self, of: &Type, name: &str) -> Option<Shape> {
        let Type::Rust(one) = of else {
            return None;
        };
        self.type_at(&one.path)?.fields.get(name).cloned()
    }

    /// `Type.NAME`, including a constant reached through a re-export.
    pub fn rust_constant(
        &mut self,
        owner: &str,
        name: &tree::Name,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let path = self.taken_type(owner).unwrap_or_default();
        if self.rust_variant(path, &name.text) {
            let path = path.to_owned();
            return self.variant(&path, name, None, whole);
        }
        let gives = self.type_at(path).and_then(|ty| ty.constants.get(&name.text));
        let Some(gives) = gives.cloned() else {
            let message = format!("`{owner}` has no public constant `{}`", name.text);
            self.wrong(Kind::Name, name.span, message);
            return self.broken();
        };

        let path = RustName::Constant(format!("{path}::{}", name.text));
        let called = Called { path, name: &name.text, of: None, known: Chosen::new() };
        self.member_value(called, gives, whole)
    }

    /// `of.name`, which is read like a method that takes nothing and lends what it gives.
    pub fn read_field(
        &mut self,
        of: Expr,
        name: &tree::Name,
        gives: Shape,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let one = of.ty.foreign().cloned().unwrap_or_default();
        let open = self.type_at(&one.path).map(|one| one.open.clone()).unwrap_or_default();
        let known = open.into_iter().zip(one.args).collect();

        let path = RustName::Field(name.text.clone());
        let called = Called { path, name: &name.text, of: Some(of), known };
        self.member_value(called, gives, whole)
    }

    /// A field or a constant as a value with no arguments.
    fn member_value(
        &mut self,
        called: Called,
        gives: Shape,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let receiver = called.of.as_ref().map(|_| Receiver::Looks);
        let signature =
            Signature { lends_itself: called.of.is_some(), ..Signature::direct(receiver, gives) };

        let written = Written { args: &[], brackets: None, wanted: None, call: whole };
        self.call_rust(called, &Ok(signature), written)
    }
}
