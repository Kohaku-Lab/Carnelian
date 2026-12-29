//! `xs.sort(key=..., reverse=...)`.

use crate::check::checker::Checker;
use crate::check::sharing::{Change, Step};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Key, Sort};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

/// How a sort is written.
const FORM: &str = "xs.sort(key=lambda x: ..., reverse=True)";

impl Checker {
    /// A sort of the list `list`, which the program writes as `written`. `span` is where `sort`
    /// stands.
    pub fn sort(
        &mut self,
        list: Expr,
        written: &str,
        args: &[tree::Arg],
        span: Span,
    ) -> (ExprKind, Type) {
        if !self.need_place(&list) {
            self.not_called(args);
            return (ExprKind::Broken, Type::None);
        }

        let sort = self.order(list, args, span);
        self.key_leaves(&sort, written);
        self.change(&sort.list, Change::Itself, written, sort.list.span);
        self.sorted_value(sort, Type::None, span)
    }

    /// `sorted(xs, key=..., reverse=...)`.
    pub fn sorted(&mut self, args: &[tree::Arg], call: &tree::Expr) -> (ExprKind, Type) {
        let [tree::Arg { name: None, value }, args @ ..] = args else {
            let message = "`sorted` takes a list first".to_owned();
            let write = "sorted(xs, key=lambda x: ...)".to_owned();
            self.wrong_type(call.span, message, "how it is written", write);
            return self.not_called(args);
        };

        let list = self.as_list(value);
        let sort = self.order(list, args, call.span);
        let ty = Type::List(Box::new(sort.ty.clone()));
        self.sorted_value(sort, ty, call.span)
    }

    /// Computes an awaited direction once, outside the comparison function.
    fn sorted_value(&mut self, mut sort: Sort, ty: Type, span: Span) -> (ExprKind, Type) {
        let make = if ty == Type::None { ExprKind::Sort } else { ExprKind::Sorted };
        let kind = |sort| make(Box::new(sort));
        if !sort.reverse.as_ref().is_some_and(Expr::waits) {
            return (kind(sort), ty);
        }

        let reverse = sort.reverse.take().unwrap();
        self.once("descending", reverse, |_, local| {
            sort.reverse = Some(local);
            Expr { kind: kind(sort), ty, span }
        })
    }

    /// `min(xs, key=...)` or `max(xs, key=...)`: the first item of the list in that order. Of several that
    /// are equal the first one comes first in either.
    pub fn best_by(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let (key, items) = args.split_last().expect("somebody saw the key");
        if items.is_empty() || items.iter().any(|item| item.name.is_some()) {
            let name = function.name();
            let message = format!("`{name}` takes a list or several values, and then the `key`");
            let write = format!("{name}(xs, key=lambda x: ...)");
            self.wrong_type(call.span, message, "how it is written", write);
            return self.not_called(args);
        }

        let list = match items {
            [list] => self.as_list(&list.value),
            _ => {
                let items = items.iter().map(|item| item.value.clone()).collect();
                self.value(&tree::Expr { kind: tree::ExprKind::List(items), span: call.span })
            }
        };
        let mut sort = self.order(list, std::slice::from_ref(key), call.span);
        let made = |kind, ty| Expr { kind, ty, span: call.span };
        sort.reverse = (function == Function::Max).then(|| made(ExprKind::Bool(true), Type::Bool));

        let ty = sort.ty.clone();
        let sorted = made(ExprKind::Sorted(Box::new(sort)), Type::List(Box::new(ty.clone())));
        let at = made(ExprKind::Int(0), Type::Int);
        (ExprKind::Index { of: Box::new(sorted), at: Box::new(at) }, ty)
    }

    /// A list, and what its order is.
    pub fn order(&mut self, list: Expr, args: &[tree::Arg], span: Span) -> Sort {
        let ty = self.need_list(&list, "this puts in order");

        let (key, reverse) = self.sort_args(args, &list, &ty);
        self.key_only_looks(key.as_ref());
        if args.iter().all(|arg| is_named(arg, "reverse")) {
            self.need_order(&ty, span, "say what to compare");
        }

        Sort { list, ty, key, reverse }
    }

    /// The `key` and the `reverse` of a sort.
    fn sort_args(
        &mut self,
        args: &[tree::Arg],
        list: &Expr,
        item: &Type,
    ) -> (Option<Key>, Option<Expr>) {
        let (mut key, mut reverse) = (None, None);

        for arg in args {
            if is_named(arg, "key") && key.is_none() {
                key = self.key(&arg.value, list, item);
            } else if is_named(arg, "reverse") && reverse.is_none() {
                reverse = Some(self.reverse(&arg.value));
            } else {
                let message = "`sort` takes one `key` and one `reverse`".to_owned();
                self.wrong_type(arg.value.span, message, "how it is written", FORM.to_owned());
            }
        }

        (key, reverse)
    }

    /// What to compare, unless that is wrong.
    fn key(&mut self, value: &tree::Expr, list: &Expr, item: &Type) -> Option<Key> {
        let Some((name, value)) = one_lambda(value) else {
            let message = "a `key` is a `lambda` for one item".to_owned();
            self.wrong_type(value.span, message, "how it is written", FORM.to_owned());
            return None;
        };

        let from = Some(list.clone());
        let lists = self.nodes(list);
        let items = self.state.heap.step(&lists, &Step::Item);
        let (item, value) = self.nested(|checker| {
            let item = checker.item_var(name, item.clone(), from, items);
            (item, checker.value(value))
        });

        self.need_order(&value.ty, value.span, "compare something else");
        Some(Key { item, value })
    }

    /// Whether the order is turned around.
    fn reverse(&mut self, value: &tree::Expr) -> Expr {
        self.expected(value, &Type::Bool, |given| {
            format!("`reverse` is True or False, and this is {given}")
        })
    }

    /// Checks that values of a type can be put in order.
    pub fn need_order(&mut self, ty: &Type, span: Span, means: &str) {
        if !self.has_order(ty) {
            let message = format!("{ty} has no order");
            self.wrong_type(span, message, means, "key=lambda x: ...".to_owned());
        }
    }

    /// Checks that a key changes nothing.
    fn key_only_looks(&mut self, key: Option<&Key>) {
        if let Some(Key { value, .. }) = key.filter(|key| !key.value.changed_vars().is_empty()) {
            let message = "a key only looks at the items, and this changes something";
            self.wrong(Kind::Type, value.span, message);
        }
    }

    /// Checks that a key does not look at the list while that is being sorted.
    fn key_leaves(&mut self, sort: &Sort, written: &str) {
        let Some((Key { value, .. }, root)) = sort.key.as_ref().zip(sort.list.root()) else {
            return;
        };

        if value.vars().contains(&root) {
            let message = format!("this looks at `{written}` while it is being sorted");
            self.wrong(Kind::Type, value.span, message);
        }
    }
}

/// Whether an argument is given under this name.
fn is_named(arg: &tree::Arg, name: &str) -> bool {
    arg.name.as_ref().is_some_and(|given| given.text == name)
}

/// The parameter and the value of a `lambda` with one parameter.
fn one_lambda(value: &tree::Expr) -> Option<(&tree::Name, &tree::Expr)> {
    let tree::ExprKind::Lambda(lambda) = &value.kind else {
        return None;
    };

    match lambda.params.as_slice() {
        [name] => Some((name, &lambda.value)),
        _ => None,
    }
}
