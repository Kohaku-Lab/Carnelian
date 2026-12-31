//! Private functions with the environment as ordinary parameters.

use std::collections::{BTreeMap, BTreeSet};

use super::binding::Definition;
use crate::check::checker::{Checker, Head};
use crate::check::values::functions::calling::forward;
use crate::program::{Closure, Expr, ExprKind, Mode, Param, Passing, Program};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Signature, Type};

/// The binding of the private function and the names of its extra parameters.
struct Lift {
    scope: Definition,
    name: String,
    inputs: BTreeMap<String, String>,
}

impl Checker {
    /// Keeps the callable signature outside and gives the recursive calls a named target.
    pub(super) fn lift(
        &mut self,
        one: &tree::Function,
        mut scope: Definition,
        body: &mut Closure,
        sig: &Signature,
    ) {
        let span = one.name.span;
        let mut helper = one.clone();
        let mut used = BTreeSet::new();
        tree::visit_function(&mut helper, &mut Names(&mut used));
        let mut name = format!("_{}_{}", one.name.text, span.start);
        while self.heads.contains_key(&name) || used.contains(&name) {
            name.push('_');
        }
        helper.name.text.clone_from(&name);

        let mut args: Vec<_> = body.params.iter().map(|&p| self.local(p, span)).collect();
        let mut inputs = BTreeMap::new();
        for (source, place) in std::mem::take(&mut scope.inputs) {
            let mut text = format!("_captured_{}", inputs.len());
            while used.contains(&text) {
                text.push('_');
            }
            inputs.insert(source, text.clone());

            let mode = if place.root().is_some_and(|id| scope.changes.contains(&id)) {
                Mode::Mutable
            } else {
                Mode::Read
            };
            helper.params.push(input(text, span, mode));
            args.push(self.narrowed(place));
        }

        let mut lift = Lift { scope, name: name.clone(), inputs };
        let head = self.local_head(&helper, &args, sig);
        tree::visit_function(&mut helper, &mut lift);

        for (input, param) in args.iter_mut().zip(&head.params).skip(body.params.len()) {
            let passed = self.passed_value(param, input.clone());
            if param.mode == Mode::Mutable {
                input.kind = ExprKind::Lend(Box::new(passed));
            } else {
                *input = passed;
            }
        }
        let extra = args[body.params.len()..].to_vec();
        self.recursive.helpers.insert(span.start, (helper, head, extra));
        delegate(body, name, args, sig, span);
    }

    /// The parameters and the open types used by the body.
    fn local_head(&mut self, helper: &tree::Function, args: &[Expr], sig: &Signature) -> Head {
        let mut head =
            Head { gives: sig.gives.clone(), raises: sig.raises.clone(), ..Head::default() };
        for (p, arg) in helper.params.iter().zip(args) {
            let name = &p.name;
            head.written.push(name.text.clone());
            let is_view = arg.root().is_some_and(|id| self.vars[id].is_view);
            if is_view && helper.gives.as_ref().is_some_and(tree::TypeName::yields) {
                let why = "this borrow would cross a yield; keep a handle or clone the input";
                self.wrong_type(arg.span, why.to_owned(), "keep a copy", "clone(x)".to_owned());
            }

            head.params.push(Param {
                name: name.text.clone(),
                ty: arg.ty.clone(),
                mode: p.mode,
                passing: Passing::Either,
                is_open: matches!(arg.ty, Type::Param(_)),
                is_view,
                boxed: false,
                default: None,
                span: Some(name.span),
            });
        }

        let types = head.params.iter().map(|p| &p.ty).chain([&head.gives]);
        for ty in types {
            for param in self.open.values() {
                if ty.has(&|t| matches!(t, Type::Param(p) if p.name == param.name))
                    && !head.generics.iter().any(|p| p.name == param.name)
                {
                    head.generics.push(param.clone());
                }
            }
        }
        head.generics.sort_by(|a, b| a.name.cmp(&b.name));
        head
    }

    /// A direct call passes each capture after the written arguments, without building a closure.
    pub(in crate::check::values::functions) fn local_call(
        &self,
        of: &Expr,
        args: &[Expr],
    ) -> Option<ExprKind> {
        let ExprKind::Local(id) = of.kind else { return None };
        let var = &self.vars[id];
        if !var.direct {
            return None;
        }
        let (helper, _, extra) = self.recursive.helpers.get(&var.site)?;
        let args = args.iter().chain(extra).cloned().collect();
        Some(named_call(helper.name.text.clone(), args))
    }

    /// Checks each lifted body with its own slots and the same rules as a top-level function.
    pub fn local_functions(&mut self, program: &mut Program) {
        while let Some((_, (helper, head, _))) = self.recursive.helpers.pop_first() {
            let name = helper.name.text.clone();
            self.heads.insert(name.clone(), head.clone());
            let body = self.function(&helper, head, None);
            self.heads.remove(&name);
            program.functions.push(body);
        }
    }
}

/// The callback delegates to a named body. Only calls of that body recurse.
fn delegate(body: &mut Closure, name: String, args: Vec<Expr>, sig: &Signature, span: Span) {
    let kind = forward(named_call(name, args), sig, span);
    body.body.clear();
    body.yields = false;
    body.value = Some(Expr { kind, span, ty: sig.gives.clone() });
}

/// A call with its hidden inputs already supplied.
fn named_call(name: String, args: Vec<Expr>) -> ExprKind {
    ExprKind::Call {
        function: name,
        is_async: false,
        types: Vec::new(),
        is_told: false,
        args,
        lent: None,
        gives_own: None,
    }
}

/// All the names in a definition, including ones in a pattern or a comprehension.
struct Names<'a>(&'a mut BTreeSet<String>);

impl tree::VisitMut for Names<'_> {
    fn name(&mut self, name: &mut tree::Name) {
        self.0.insert(name.text.clone());
    }

    fn expr(&mut self, value: &mut tree::Expr) {
        if let Some(name) = value.name() {
            self.0.insert(name.to_owned());
        }
    }
}

impl tree::VisitMut for Lift {
    /// Only rewrite uses that resolved to these exact bindings in the original scope.
    fn expr(&mut self, expr: &mut tree::Expr) {
        if let tree::ExprKind::Name(text) = &mut expr.kind {
            if let Some(source) = self.scope.reads.get(&expr.span.start) {
                if let Some(input) = self.inputs.get(source) {
                    text.clone_from(input);
                }
            }
            return;
        }

        let tree::ExprKind::Call { callee, args } = &mut expr.kind else { return };
        if !self.scope.calls.contains(&callee.span.start) || callee.name().is_none() {
            return;
        }
        callee.kind = tree::ExprKind::Name(self.name.clone());
        for text in self.inputs.values() {
            let kind = tree::ExprKind::Name(text.clone());
            let value = tree::Expr { kind, span: callee.span };
            args.push(tree::Arg { name: None, value });
        }
    }
}

/// A hidden parameter whose type is already known.
fn input(text: String, span: Span, mode: Mode) -> tree::Param {
    let name = tree::Name { text, span };
    let ty = tree::TypeName {
        form: tree::TypeForm::LeftOut,
        name: name.clone(),
        args: Vec::new(),
        or_none: false,
        is_view: false,
        is_own: false,
    };
    tree::Param { name, ty, mode, passing: Passing::Either, default: None }
}
