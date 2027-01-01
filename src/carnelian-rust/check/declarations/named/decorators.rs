//! Which functions may wrap another function at its declaration.

use std::collections::BTreeSet;

use crate::check::checker::{Checker, Head};
use crate::check::views::View;
use crate::program::{Mode, Passing};
use crate::syntax::tree::{Expr, ExprKind, Function, Item, Module, StmtKind};
use crate::types::{Signature, Taken, Type};

impl Checker {
    /// Checks each decorator against the function immediately below it.
    pub fn decorators(&mut self, module: &Module) {
        let mut prior = BTreeSet::new();
        for item in &module.items {
            let Item::Function(function) = item else { continue };

            for mark in &function.decorators {
                let head = &self.heads[&function.name.text];
                if let Some(why) = cannot_wrap(head) {
                    let message = format!(
                        "`{}` {why}; a decorator needs a fixed signature",
                        function.name.text
                    );
                    let write = format!("remove `@{}`", mark.text);
                    self.wrong_type(mark.span, message, "call it directly", write);
                    continue;
                }

                let expected = signature(head);
                let write = wrapper_head(&mark.text, head, &expected);
                let known = prior.contains(&mark.text) || self.near.contains_key(&mark.text);
                let factory = self.heads.get(&self.full(&mark.text));
                let Some(factory) = factory.filter(|_| known) else {
                    let message = format!(
                        "`@{}` must name an imported function or one defined above",
                        mark.text
                    );
                    self.wrong_type(mark.span, message, "write it above", write);
                    continue;
                };

                if !matches_signature(factory, &expected) {
                    let message = format!(
                        "`@{}` must take and return the same function of type {expected}",
                        mark.text
                    );
                    self.wrong_type(mark.span, message, "use this signature", write);
                    continue;
                }

                if !factory.only_wraps {
                    let message = format!("`@{}` runs code while building its wrapper, which is built only on first use", mark.text);
                    let repair = wrapper_example(head, factory);
                    let what = "move the work into the inner function";
                    self.wrong_type(mark.span, message, what, repair);
                }
            }
            prior.insert(&function.name.text);
        }
    }
}

/// The declaration of a decorator with this exact callback type.
fn wrapper_head(name: &str, head: &Head, expected: &Type) -> String {
    let grouped = format!("({expected})");
    let param = if head.raises.len() > 1 { grouped.clone() } else { expected.to_string() };
    let result = if head.raises.is_empty() { expected.to_string() } else { grouped };
    format!("def {name}(f: {param}) -> {result}:")
}

/// A wrapper that forwards the decorated function's arguments.
fn wrapper_example(head: &Head, factory: &Head) -> String {
    let args = head.params.iter().map(|one| one.name.as_str()).collect::<Vec<_>>().join(", ");
    let name = &factory.params[0].name;
    let pass = if head.raises.is_empty() { "" } else { " or raise" };
    format!("return lambda {args}: {name}({args}){pass}")
}

/// The type of the function that a decorator receives and returns.
fn signature(head: &Head) -> Type {
    let takes = head.params.iter().map(|one| Taken {
        ty: one.ty.clone(),
        is_open: false,
        is_own: false,
        mutable: one.mode == crate::program::Mode::Mutable,
    });
    Type::Function(Box::new(Signature {
        takes: takes.collect(),
        gives: head.gives.clone(),
        raises: head.raises.clone(),
        failure: None,
    }))
}

/// Why a declaration does not have the shape of a callback.
fn cannot_wrap(head: &Head) -> Option<&'static str> {
    if !head.generics.is_empty() {
        return Some("leaves a type open");
    }
    if head.view != View::None {
        return Some("returns a view instead of an owned result");
    }
    if head.gives_own.is_some() {
        return Some("returns an `own` result instead of a pointer");
    }
    if head.is_test {
        return Some("is a test rather than a callable function");
    }

    for param in &head.params {
        if param.mode != Mode::Read {
            return Some("changes or takes an argument");
        }
        if param.passing != Passing::Either {
            return Some("requires starred or keyword arguments");
        }
    }
    None
}

/// Whether the decorator receives one callback and gives one of exactly that type.
fn matches_signature(factory: &Head, expected: &Type) -> bool {
    let [param] = factory.params.as_slice() else { return false };
    factory.generics.is_empty()
        && factory.raises.is_empty()
        && factory.view == View::None
        && factory.gives_own.is_none()
        && factory.gives == param.ty
        && matches!((&param.ty, expected), (Type::Function(a), Type::Function(b))
            if a.takes == b.takes && a.gives == b.gives && a.same_errors(b))
        && param.mode == Mode::Read
        && param.passing == Passing::Either
}

/// Whether initialization only returns a lambda, the input callback or a local function.
pub(crate) fn only_wraps(wrapper: &Function) -> bool {
    let Some((last, before)) = wrapper.body.split_last() else { return false };
    let Some(first) = wrapper.params.first() else { return false };
    let mut known = vec![first.name.text.as_str()];
    for line in before {
        let StmtKind::Function(inner) = &line.kind else { return false };
        known.push(&inner.name.text);
    }

    match &last.kind {
        StmtKind::Return(Some(Expr { kind: ExprKind::Lambda(_), .. })) => true,
        StmtKind::Return(Some(Expr { kind: ExprKind::Name(name), .. })) => {
            known.contains(&name.as_str())
        }
        _ => false,
    }
}
