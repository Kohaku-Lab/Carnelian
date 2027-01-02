//! Evaluating `key=` arguments for `sort`, `sorted`, `min`, and `max`, plus callable refusals.

use crate::check::checker::{Checker, Head};
use crate::check::values::calls::many;
use crate::check::values::{fitted, opened};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Key, Mode, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// How a sort is written.
const FORM: &str = "xs.sort(key=lambda x: ..., reverse=True)";

impl Checker {
    /// What to compare, unless that is wrong, plus any pre-evaluated function expression.
    pub fn key(
        &mut self,
        value: &tree::Expr,
        list: &Expr,
        item: &Type,
    ) -> (Option<Key>, Option<(VarId, Expr)>) {
        self.tell(value, std::slice::from_ref(item));
        if let tree::ExprKind::Lambda(lambda) = &value.kind {
            if lambda.params.iter().any(|p| p.mode == Mode::Mutable) {
                self.wrong(Kind::Type, value.span, "a `key` cannot change its item");
                return (None, None);
            }

            let Some(name) = lambda.item_name() else {
                let message = if super::inner::special(&lambda.params) {
                    "a key lambda with defaults or starred parameters is not supported yet"
                } else {
                    "a `key` takes one item"
                }
                .to_owned();
                self.wrong_type(value.span, message, "how it is written", FORM.to_owned());
                return (None, None);
            };

            return (Some(self.key_body(name, list, item, |c, _| c.value(&lambda.value))), None);
        }

        if self.is_direct_callable(value, true) {
            let name = tree::Name { text: "item".to_owned(), span: value.span };
            let key = self.key_body(&name, list, item, |c, _| {
                c.apply_direct_callable(value, &name, item, true)
                    .unwrap_or_else(|| c.broken_at(value.span))
            });
            return (Some(key), None);
        }
        self.key_from_value(value, list, item)
    }

    /// Evaluates a key body with `name` bound to an item of `list`.
    fn key_body(
        &mut self,
        name: &tree::Name,
        list: &Expr,
        item: &Type,
        body: impl FnOnce(&mut Self, VarId) -> Expr,
    ) -> Key {
        let (var, value) = self.nested(|checker| {
            let var = checker.item_var(name, item.clone(), Some(list.clone()));
            (var, body(checker, var))
        });

        self.need_order(&value.ty, value.span, "compare something else");
        Key { item: var, value }
    }

    /// Evaluates a function value expression as a `key`, holding non-locals once before sorting.
    fn key_from_value(
        &mut self,
        value: &tree::Expr,
        list: &Expr,
        item: &Type,
    ) -> (Option<Key>, Option<(VarId, Expr)>) {
        let func = self.value(value);
        if func.ty == Type::Broken {
            return (None, None);
        }
        let Type::Function(sig) = func.ty.clone() else {
            let message = format!("a `key` is a function for one item, and this is {}", func.ty);
            self.wrong_type(value.span, message, "how it is written", FORM.to_owned());
            return (None, None);
        };

        if !sig.raises.is_empty() {
            self.wrong(Kind::Type, value.span, "a `key` cannot be a function that may fail");
            return (None, None);
        }

        let [taken] = sig.takes.as_slice() else {
            let count = many(sig.takes.len());
            let message = format!("a `key` takes 1 value, and this takes {count}");
            self.wrong(Kind::Type, value.span, message);
            return (None, None);
        };

        if taken.mutable {
            self.wrong(Kind::Type, value.span, "a `key` cannot change its item");
            return (None, None);
        }
        if taken.ty != Type::Broken && *item != Type::Broken && !taken.ty.takes(item) {
            let message = format!("this `key` takes {}, and the items are {item}", taken.ty);
            self.wrong(Kind::Type, value.span, message);
            return (None, None);
        }

        let (of, held) = match &func.kind {
            ExprKind::Local(_) => (func, None),
            _ => {
                let var = self.variable("key", func.ty.clone(), Role::Waiting, func.span);
                (self.local(var, value.span), Some((var, func)))
            }
        };

        let name = tree::Name { text: "item".to_owned(), span: value.span };
        let key = self.key_body(&name, list, item, |checker, var| {
            let arg = checker.as_any(checker.local(var, value.span), &taken.ty);
            let arg = opened(fitted(arg, &taken.ty), taken.is_open, false);
            let (kind, ty) = checker.called_value(of, vec![arg], sig.gives.clone());
            Expr { kind, ty, span: value.span }
        });
        (Some(key), held)
    }

    /// Evaluates a synthesized direct call without outer error handling, rejecting failing callables.
    pub(super) fn eval_direct_call(
        &mut self,
        synth: &tree::Expr,
        label: &str,
        span: Span,
        is_method: bool,
        for_key: bool,
    ) -> Expr {
        let rescues = std::mem::take(&mut self.rescues);
        let tries = std::mem::take(&mut self.tries);
        let before = self.found.len();
        let expr = self.last_value(synth);
        self.rescues = rescues;
        self.tries = tries;

        if self.found[before..].iter().any(|one| one.kind == Kind::Error) {
            self.found.truncate(before);
            self.mark_rescue_used();
            self.refuse_failing(label, span, is_method, for_key);
            return self.broken_at(span);
        }
        expr
    }

    /// Rejects `async`, `raises`, or `mutable` functions/methods passed as a key or callback.
    pub(super) fn refused_head(
        &mut self,
        label: &str,
        head: &Head,
        span: Span,
        is_method: bool,
        for_key: bool,
    ) -> bool {
        if head.is_async {
            let role = if for_key { "a `key`" } else { "a callback" };
            let write = match is_method {
                true => {
                    format!("lambda x: await x.{}()", label.rsplit('.').next().unwrap_or(label))
                }
                false => format!("lambda x: await {label}(x)"),
            };
            let message = format!("`{label}` is async and cannot be used as {role}");
            self.wrong_type(span, message, "say what to do instead", write);
            return true;
        }

        if !head.raises.is_empty() {
            self.mark_rescue_used();
            self.refuse_failing(label, span, is_method, for_key);
            return true;
        }

        let mutates = match is_method {
            true => head.receiver == Some(Mode::Mutable),
            false => head.params.first().is_some_and(|param| param.mode == Mode::Mutable),
        };
        if mutates {
            self.refuse_mutating(label, span, for_key);
        }
        mutates
    }

    /// Reports that a function or method may fail and cannot be passed directly.
    fn refuse_failing(&mut self, label: &str, span: Span, is_method: bool, for_key: bool) {
        let role = if for_key { "a `key`" } else { "a callback" };
        let message = format!("`{label}` may fail, and cannot be used as {role}");
        let write = match is_method {
            true => format!("lambda x: x.{}() or stop", label.rsplit('.').next().unwrap_or(label)),
            false => format!("lambda x: {label}(x) or stop"),
        };
        self.wrong_type(span, message, "say what to do instead", write);
    }

    /// Reports that a function or method mutates its item and cannot be passed directly.
    pub(super) fn refuse_mutating(&mut self, label: &str, span: Span, for_key: bool) {
        let tail =
            if for_key { "a `key` only looks at the items" } else { "such a function cannot" };
        self.wrong(Kind::Type, span, format!("`{label}` changes what it is given, and {tail}"));
    }
}
