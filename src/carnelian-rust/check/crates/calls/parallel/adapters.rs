//! Slice extension methods and the parallel iterator operations that retain their input.

use crate::check::checker::Checker;
use crate::check::crates::traits::{fits, shape_of, with_types, DEEP};
use crate::check::crates::{Called, Written};
use crate::imports::{Bounds, Closure, Open, Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// The trait that lends an iterator for the data behind a reference.
const REFS: &str = "rayon::iter::IntoParallelRefIterator";
/// The trait implemented by parallel iterators.
const PAR: &str = "rayon::iter::ParallelIterator";
/// A parallel adapter with a concrete closure parameter.
const MAP: &str = "rayon::iter::Map";

impl Checker {
    /// A method of an imported parallel trait, after ordinary method lookup.
    pub fn parallel_method(
        &mut self,
        of: &Expr,
        name: &tree::Name,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        let method = name.text.as_str();
        let path = match (method, &of.ty) {
            ("par_iter", Type::List(_)) => REFS,
            ("map" | "sum", Type::Rust(one))
                if one.path == MAP || one.path == "rayon::slice::Iter" =>
            {
                PAR
            }
            _ => return None,
        };

        if !self.taken.keys().any(|key| self.taken_trait(key) == Some(path))
            || !self.trait_at(path).is_some_and(|methods| methods.contains_key(method))
        {
            let import = format!("from rust.rayon.iter import {}", path.rsplit("::").next()?);
            self.wrong_type(
                name.span,
                format!("`{method}` needs `{path}`"),
                "import the trait",
                import,
            );
            return Some(self.not_called(how.args));
        }

        if method == "par_iter" && self.shared_items(of, name) {
            return Some(self.not_called(how.args));
        }
        let sig = match method {
            "par_iter" => self.lent_iterator(&of.ty),
            "map" => self.parallel_item(&of.ty).map(|item| mapper(&of.ty, item)),
            _ => self.parallel_item(&of.ty).and_then(|item| sum(item, how.wanted)),
        };

        let Some(sig) = sig else {
            let (why, hint) = match method {
                "sum" => ("the sum needs a numeric result type", "total: int = mapped.sum()"),
                _ => (
                    "these items cannot be shared between threads",
                    "scores = [p.hp for p in players]",
                ),
            };
            self.wrong_type(name.span, why.into(), "write", hint.into());
            return Some(self.not_called(how.args));
        };

        let path = RustName::OfTrait(path.into(), name.text.clone());
        let called = Called { path, name: method, of: Some(of.clone()), known: Chosen::new() };
        let mut result = self.ordinary_call(called, &Ok(sig), how);
        self.adapter_loans(&mut result, method);
        Some(result)
    }

    /// The two written item types of a function that returns a local list.
    pub fn list_annotations(&mut self, function: &tree::Function) {
        let Some(result) = &function.gives else { return };
        if result.name.text != "list" {
            return;
        }

        let returned = function
            .body
            .iter()
            .filter_map(|line| match &line.kind {
                tree::StmtKind::Return(Some(value)) => value.name(),
                _ => None,
            })
            .collect::<Vec<_>>();
        let [local] = returned.as_slice() else { return };

        for line in &function.body {
            let tree::StmtKind::Assign { name, ty: Some(ty), .. } = &line.kind else { continue };
            if name.text == *local && ty.name.text == "list" {
                let source = (result.name.span, name.text.clone(), ty.name.span);
                self.lists.results.insert(function.name.text.clone(), source);
            }
        }
    }

    /// The function supplying a list directly or through another local name.
    pub fn list_origin(&mut self, var: usize, value: &Expr) {
        if !matches!(value.ty, Type::List(_)) {
            return;
        }
        if let Some(root) = value.root() {
            let source = self.lists.aliases.get(&root).copied().unwrap_or(root);
            self.lists.aliases.insert(var, source);
        } else {
            self.lists.aliases.remove(&var);
        }

        let source = match &value.kind {
            ExprKind::Call { function, .. } => Some(function.clone()),
            ExprKind::Local(root) => self.lists.sources.get(root).cloned(),
            _ => None,
        };
        self.lists.sources.remove(&var);
        if let Some(source) = source {
            self.lists.sources.insert(var, source);
        }
    }

    /// A list of local handles cannot cross worker threads as a slice of values.
    fn shared_items(&mut self, of: &Expr, name: &tree::Name) -> bool {
        let Type::List(item) = &of.ty else { return false };
        if !item.can_change() || matches!(**item, Type::Own(_)) {
            return false;
        }
        let origin = match &of.kind {
            ExprKind::Call { function, .. } => Some(function),
            _ => of.root().and_then(|var| self.lists.sources.get(&var)),
        };

        let mut why =
            format!("the items in {} are shared locally and cannot go to other threads", of.ty);
        if let Some(function) = origin {
            if let Some((result, local, declared)) = self.lists.results.get(function) {
                let first = self.own_source.place(result.start).line;
                let second = self.own_source.place(declared.start).line;
                why.push_str(&format!("; change the return type of `{function}` on line {first} and the type of `{local}` on line {second}"));
            }
        }
        let hint = format!("list[own {item}]");
        self.wrong_type(name.span, why, "store the items directly", hint);
        true
    }

    /// The concrete iterator named by the forwarding implementation on a slice.
    fn lent_iterator(&self, ty: &Type) -> Option<Signature> {
        let Type::List(element) = ty else { return None };
        let element = element.held();
        if !shareable(element) || !self.has_rust_trait(element, "std::marker::Sync") {
            return None;
        }
        let rules = || self.all_apis().flat_map(|api| &api.impls);

        let mut candidates =
            rules().filter(|r| r.of == REFS && matches!(r.target, Shape::OpenRef(_)));
        let forwarded = candidates.next()?;
        if candidates.any(|other| other != forwarded) {
            return None;
        }

        let source = forwarded.open.first()?.traits.first()?;
        let Shape::Open(project) = forwarded.associated.get("Iter")? else { return None };
        let Shape::Open(item) = forwarded.associated.get("Item")? else { return None };

        let mut candidates = rules().filter(|r| r.of == *source).filter_map(|r| {
            let Shape::Items(inner) = &r.target else { return None };
            let mut known = Chosen::new();
            if !fits(inner, element, &mut known) || !self.meets(&r.open, &known, DEEP) {
                return None;
            }

            let gives = with_types(r.associated.get(project)?, &known);
            let ty = self.type_of_shape(&gives, &known)?;
            if self.parallel_item(&ty)? != with_types(r.associated.get(item)?, &known) {
                return None;
            }
            let mut sig = Signature::direct(Some(Receiver::Looks), gives);
            sig.lends_itself = true;
            Some(sig)
        });
        let first = candidates.next()?;
        candidates.all(|other| other == first).then_some(first)
    }

    /// The associated item of a slice iterator or a mapping adapter.
    fn parallel_item(&self, ty: &Type) -> Option<Shape> {
        if let Type::Rust(one) = ty {
            if one.path == MAP && one.borrows {
                let Type::Function(callback) = one.args.get(1)? else { return None };
                return Some(shape_of(&callback.gives));
            }
        }
        let (rule, known) = self.rule_for(ty, PAR, DEEP)?;
        Some(with_types(rule.associated.get("Item")?, &known))
    }

    /// The source and callback captures retained by a returned adapter.
    fn adapter_loans(&mut self, result: &mut (ExprKind, Type), method: &str) {
        let (ExprKind::Rust(call), Type::Rust(ty)) = result else { return };
        if method == "sum" {
            return;
        }
        ty.is_clone = false;
        ty.can_change = false;
        ty.borrows = true;
        call.borrows = (0..=call.args.len()).collect();

        let Some(of) = &call.of else { return };
        let mut owners = self.owners(of);

        if method == "par_iter" {
            self.lists.borrowed = true;
            if let ExprKind::Local(root) = of.kind {
                owners.insert(root);
                call.temporary = None;
            } else {
                call.temporary = Some(of.span);
            }
        } else {
            call.temporary = super::temporary(of);
        }

        for arg in &call.args {
            if let ExprKind::Closure(closure) = &arg.kind {
                self.parallel_return(arg);

                for capture in &closure.looks {
                    if !shareable(&capture.ty) || capture.ty.can_change() {
                        self.wrong_type(
                            capture.span,
                            "this capture holds a local pointer".into(),
                            "capture data instead",
                            "score = player.hp".into(),
                        );
                    }

                    owners.extend(capture.root());
                }
            } else {
                self.need_inline_callback(arg);
            }
        }
        call.looks_into = owners.into_iter().collect();
        call.looks_into.sort_unstable();
    }
}

/// Data that has no local sharing pointer at the outer layer.
pub(super) fn shareable(ty: &Type) -> bool {
    match ty {
        Type::Int | Type::Bool | Type::Float | Type::Str | Type::Bytes | Type::Sized(_) => true,
        Type::Rust(one) => !one.borrows,
        Type::Tuple(parts) => parts.iter().all(shareable),
        Type::Maybe(inner) => shareable(inner),
        _ => false,
    }
}

/// A callback retained in the adapter itself, not behind a function pointer.
fn mapper(of: &Type, item: Shape) -> Signature {
    let item = match item {
        Shape::Seen(inner) => match *inner {
            Shape::Type(path, args) => Shape::TypeRef(path, args),
            _ => Shape::Seen(inner),
        },
        other => other,
    };

    let bounds = Bounds { sync: true, send: true, ..Bounds::default() };
    let gives = Shape::Open("R".into());
    let callback =
        Shape::Function(Box::new(Closure { bounds, takes: vec![item], gives, raises: None }));
    let result = Shape::Type(MAP.into(), vec![shape_of(of), callback.clone()]);
    let mut sig = Signature::direct(Some(Receiver::UsesUp), result);

    sig.open.push(Open {
        name: "R".into(),
        traits: vec!["std::marker::Send".into()],
        equalities: vec![],
    });
    sig.params.push(("map_op".into(), callback));
    sig
}

/// A parallel reduction to the requested numeric type.
fn sum(item: Shape, wanted: Option<&Type>) -> Option<Signature> {
    let ty = wanted?;
    let expected = shape_of(ty);
    if !matches!(ty, Type::Int | Type::Float) || item.clone().owned() != expected {
        return None;
    }
    Some(Signature::direct(Some(Receiver::UsesUp), expected))
}
