//! A unique implementation on a concrete input, by value or by shared reference.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::check::crates::traits::{fits, shape_of, with_types, DEEP};
use crate::check::crates::Written;
use crate::diagnostics::Kind;
use crate::imports::{Impl, Open, Shape, Signature};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// A single implementation and the types it binds for this argument.
type Witness<'a> = (&'a Impl, Chosen);

/// Each required trait can have a witness on the value, on its shared reference, or on both.
#[derive(Default)]
struct Evidence<'a> {
    owned: Option<Witness<'a>>,
    borrowed: Option<Witness<'a>>,
}

/// Whether this equality came from a projection in the function signature.
fn projected(shape: &Shape) -> bool {
    matches!(shape, Shape::Open(key) if key.starts_with("@project:"))
}

/// Whether the value or a nested component borrows a Rust object.
fn borrowed(ty: &Type) -> bool {
    ty.has(&|part| matches!(part, Type::Rust(inner) if inner.borrows))
}

impl Evidence<'_> {
    /// A declared associated type, including an explicit forwarding definition on a reference.
    fn part(&self, name: &str, by_ref: bool) -> Option<Shape> {
        let (rule, known) = if by_ref { &self.borrowed } else { &self.owned }.as_ref()?;
        let shape = rule.associated.get(name)?;
        if by_ref && matches!(shape, Shape::Open(key) if key == "@delegate") {
            return self.part(name, false);
        }
        Some(with_types(shape, known))
    }
}

impl Checker {
    /// An untyped integer literal can take the unique Rust width allowed by its bound.
    fn integer_input(&self, sig: &Signature, known: &mut Chosen, written: Written) {
        let [(param, Shape::Open(id))] = sig.params.as_slice() else { return };
        let [arg] = written.args else { return };
        if known.contains_key(id)
            || written.brackets.is_some()
            || arg.name.as_ref().is_some_and(|n| n.text != *param)
        {
            return;
        }
        let literal = match &arg.value.kind {
            tree::ExprKind::Unary(tree::Unary::Negative, inner) => &inner.kind,
            kind => kind,
        };

        let Some(bound) = sig.open.iter().find(|one| one.name == *id) else { return };
        let default = self.numbers.integer();
        if !matches!(literal, tree::ExprKind::Int(_))
            || self.given_as(&default, &bound.traits).is_some()
        {
            return;
        }
        let Some(Shape::Int(width)) = self.given_as(&Type::Int, &bound.traits) else { return };
        if let Some(size) = crate::types::Size::named(&width) {
            known.insert(id.clone(), Type::Sized(size));
        }
    }

    /// The first argument determines the projected types before the callback bodies are checked.
    pub(in crate::check::crates) fn project_inputs(
        &self,
        sig: &mut Signature,
        known: &mut Chosen,
        written: Written,
    ) -> Result<(), String> {
        self.integer_input(sig, known, written);
        let Some(owner) =
            sig.open.iter().find(|p| p.equalities.iter().any(|eq| projected(&eq.shape)))
        else {
            return Ok(());
        };
        let err = format!(
            "give the first argument a name and a concrete type to determine `{}`",
            owner.name
        );
        let Some(first) = written.args.first() else { return Err(err) };
        let tree::ExprKind::Name(name) = &first.value.kind else { return Err(err) };
        let ty = &self.meaning(name).ok_or_else(|| err.clone())?.place.ty;
        if !matches!(ty, Type::Rust(_))
            || borrowed(ty)
            || sig.is_async
            || written.brackets.is_some()
        {
            return Err(err);
        }

        let Some((param, Shape::Open(id))) = sig.params.first() else { return Err(err) };
        if *id != owner.name || first.name.as_ref().is_some_and(|n| n.text != *param) {
            return Err(err);
        }
        let another = |s: &Shape| matches!(s, Shape::Open(n) | Shape::OpenRef(n) | Shape::OpenMut(n) if n == id);
        if sig.params.iter().skip(1).any(|(_, p)| p.has(&another))
            || sig.gives.has(&another)
            || sig.error_args.iter().any(|p| p.has(&another))
        {
            return Err(err);
        }

        let by_ref = self.resolve_parts(ty, owner, known)?;
        let Shape::Type(path, args) = shape_of(ty) else { return Err(err) };
        let name = owner.name.clone();
        sig.params[0].1 = if by_ref { Shape::TypeRef(path, args) } else { Shape::Type(path, args) };
        sig.open.retain(|p| p.name != name);
        for open in sig.open.iter().filter(|o| o.name.starts_with("@project:")) {
            if !self.meets(std::slice::from_ref(open), known, DEEP) {
                return Err(format!(
                    "`{ty}` does not meet the requirements on `{}`",
                    open.name.trim_start_matches("@project:")
                ));
            }
        }
        check_positions(sig, known)
    }

    /// Resolve the whole signature from one form of its receiver, not a mix of two forms.
    fn resolve_parts(&self, ty: &Type, owner: &Open, known: &mut Chosen) -> Result<bool, String> {
        let mut proofs = BTreeMap::new();
        for path in owner.traits.iter().chain(owner.equalities.iter().map(|eq| &eq.owner)) {
            proofs.entry(path.as_str()).or_insert_with(Evidence::default);
        }

        for rule in self.all_apis().flat_map(|api| &api.impls) {
            let Some(proof) = proofs.get_mut(rule.of.as_str()) else { continue };
            let Some((by_ref, choices)) = self.witness(ty, rule) else { continue };
            let slot = if by_ref { &mut proof.borrowed } else { &mut proof.owned };
            if slot.as_ref().is_some_and(|(other, _)| *other != rule) {
                return Err(format!("more than one implementation of `{}` fits `{ty}`", rule.of));
            }
            *slot = Some((rule, choices));
        }

        let owned = proofs.values().all(|p| p.owned.is_some());
        let by_ref = proofs.values().all(|p| p.borrowed.is_some());
        if owned && by_ref {
            return Err(format!("more than one form of `{ty}` fits the first argument"));
        }
        if !owned && !by_ref {
            return Err(format!(
                "`{ty}` does not supply a single matching implementation for {}",
                proofs.keys().copied().collect::<Vec<_>>().join(" and ")
            ));
        }

        for eq in &owner.equalities {
            let why = || format!("cannot determine `{}::{}` for `{ty}`", eq.owner, eq.name);
            let proof = proofs.get(eq.owner.as_str()).ok_or_else(why)?;
            let shape = proof.part(&eq.name, by_ref).ok_or_else(why)?;
            let actual = self.type_of_shape(&shape, &Chosen::new()).ok_or_else(why)?;

            if !projected(&eq.shape)
                || shape_of(&actual) != shape
                || !fits(&eq.shape, &actual, known)
            {
                return Err(why());
            }
        }
        Ok(by_ref)
    }

    /// One compatible receiver with all its implementation requirements satisfied.
    fn witness(&self, ty: &Type, rule: &Impl) -> Option<(bool, Chosen)> {
        let mut known = Chosen::new();
        let by_ref = match &rule.target {
            Shape::TypeRef(p, args) => {
                let target = Shape::Type(p.clone(), args.clone());
                fits(&target, ty, &mut known).then_some(true)?
            }
            Shape::Type(..) => fits(&rule.target, ty, &mut known).then_some(false)?,

            Shape::OpenRef(name) => {
                let forward =
                    rule.open.iter().any(|p| p.name == *name && p.traits.contains(&rule.of));
                if !forward {
                    return None;
                }
                known.insert(name.clone(), ty.clone());
                true
            }
            _ => return None,
        };

        self.resolve_bounds(&rule.open, &mut known, DEEP).ok()?;
        self.meets(&rule.open, &known, DEEP).then_some((by_ref, known))
    }

    /// Check callback results inferred from their bodies as well as declared projections.
    pub(in crate::check::crates) fn check_callbacks(
        &mut self,
        args: &[Expr],
        takes: &[Shape],
        known: &Chosen,
        output: &Type,
        span: Span,
    ) {
        self.check_thread_callbacks(args, takes);
        if !known.keys().any(|key| key.starts_with("@project:")) {
            return;
        }
        if borrowed(output) {
            self.wrong(
                Kind::Type,
                span,
                "a borrowed callback value cannot be returned from this call",
            );
            return;
        }

        let owner = args.first().and_then(Expr::root);
        for arg in args.iter().skip(1) {
            arg.walk(&mut |part| {
                let ExprKind::Closure(callback) = &part.kind else { return };
                if borrowed(&callback.gives) {
                    self.wrong(
                        Kind::Type,
                        part.span,
                        "a callback cannot return a borrowed value; return a field or a copy",
                    );
                }

                if let (Some(root), Some(value)) = (owner, &callback.value) {
                    if value.changed_vars().contains(&root) || part.changed_vars().contains(&root) {
                        self.wrong(
                            Kind::Type,
                            part.span,
                            "the first argument is still borrowed while this callback runs",
                        );
                    }
                }
            });
        }
    }
}

/// A borrowed projection is confined to an immediate callback's input.
fn check_positions(sig: &Signature, known: &Chosen) -> Result<(), String> {
    let local = |s: &Shape| match s {
        Shape::Open(name) | Shape::OpenRef(name) | Shape::OpenMut(name) => {
            known.get(name).is_some_and(borrowed)
        }
        _ => false,
    };
    let why = "a borrowed value can only be read inside this callback";
    if sig.gives.has(&local) || sig.error_args.iter().any(|p| p.has(&local)) {
        return Err(why.into());
    }

    for (_, param) in &sig.params {
        if !param.has(&local) {
            continue;
        }

        let Shape::Function(f) = param else { return Err(why.into()) };
        if f.bounds.is_static
            || f.bounds.send
            || f.bounds.sync
            || f.gives.has(&local)
            || f.takes.iter().any(|p| p.has(&local) && !projected(p))
        {
            return Err(why.into());
        }
    }
    Ok(())
}
