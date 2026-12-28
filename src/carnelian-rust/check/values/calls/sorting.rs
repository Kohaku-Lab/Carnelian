//! `xs.sort(key=..., reverse=...)`.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Key, Sort};
use crate::source::Span;
use crate::syntax::tree;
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
        let ty = self.need_list(&list, "`sort` works on");

        if !list.is_place() {
            let message = "only a list with a name can be sorted".to_owned();
            self.wrong_type(list.span, message, "give it one first", "own = ...".to_owned());
            return (ExprKind::Broken, Type::None);
        }
        self.may_change(&list, written, list.span);

        let (key, reverse) = self.sort_args(args, &list, &ty);
        self.key_leaves(&list, written, key.as_ref());
        if args.iter().all(|arg| is_named(arg, "reverse")) {
            self.need_order(&ty, span, "say what to compare");
        }

        (ExprKind::Sort(Box::new(Sort { list, ty, key, reverse })), Type::None)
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

        let (item, value) =
            self.with_item(name, item.clone(), list, |checker| checker.value(value));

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
    fn need_order(&mut self, ty: &Type, span: Span, means: &str) {
        if !ty.has_order() {
            let message = format!("{ty} has no order");
            self.wrong_type(span, message, means, "key=lambda x: ...".to_owned());
        }
    }

    /// Checks that a key does not look at the list while it is being sorted.
    fn key_leaves(&mut self, list: &Expr, written: &str, key: Option<&Key>) {
        let Some(Key { value, .. }) = key else {
            return;
        };

        if list.root().is_some_and(|root| value.vars().contains(&root)) {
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
