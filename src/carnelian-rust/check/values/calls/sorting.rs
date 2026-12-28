//! `xs.sort(key=..., reverse=...)`.

use crate::check::checker::{Checker, Local};
use crate::check::sharing::Owner;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Key, Sort};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// How a sort is written.
const FORM: &str = "xs.sort(key=lambda x: ..., reverse=True)";

impl Checker {
    /// A sort of the list `of`. `span` is where `sort` stands.
    pub fn sort(&mut self, of: &Expr, args: &[tree::Arg], span: Span) -> (ExprKind, Type) {
        let item = self.need_list(of, "`sort` works on");

        let ExprKind::Local(list) = &of.kind else {
            let message = "only a list with a name can be sorted".to_owned();
            self.wrong_type(of.span, message, "give it one first", "own = ...".to_owned());
            return (ExprKind::Broken, Type::None);
        };
        self.may_change(list, of.span);

        let (key, reverse) = self.sort_args(args, &item);
        self.key_leaves(list, key.as_ref());
        if args.iter().all(|arg| is_named(arg, "reverse")) {
            self.need_order(&item, span, "say what to compare");
        }

        let sort = Sort { list: list.clone(), item, key, reverse };
        (ExprKind::Sort(Box::new(sort)), Type::None)
    }

    /// The `key` and the `reverse` of a sort.
    fn sort_args(&mut self, args: &[tree::Arg], item: &Type) -> (Option<Key>, Option<Expr>) {
        let (mut key, mut reverse) = (None, None);

        for arg in args {
            if is_named(arg, "key") && key.is_none() {
                key = self.key(&arg.value, item);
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
    fn key(&mut self, value: &tree::Expr, item: &Type) -> Option<Key> {
        let Some((name, value)) = one_lambda(value) else {
            let message = "a `key` is a `lambda` for one item".to_owned();
            self.wrong_type(value.span, message, "how it is written", FORM.to_owned());
            return None;
        };

        let owner = Owner::Shared("is an item of another list".to_owned());
        let local = Local { ty: item.clone(), owner };
        let value = self.with_local(name, local, |checker| checker.value(value));

        self.need_order(&value.ty, value.span, "compare something else");
        Some(Key { name: name.to_owned(), value })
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
    fn key_leaves(&mut self, list: &str, key: Option<&Key>) {
        let Some(Key { name, value }) = key else {
            return;
        };

        if name != list && value.names().contains(list) {
            let message = format!("this looks at `{list}` while it is being sorted");
            self.wrong(Kind::Type, value.span, message);
        }
    }
}

/// Whether an argument is given under this name.
fn is_named(arg: &tree::Arg, name: &str) -> bool {
    arg.name.as_ref().is_some_and(|given| given.text == name)
}

/// The parameter and the value of a `lambda` with one parameter.
fn one_lambda(value: &tree::Expr) -> Option<(&str, &tree::Expr)> {
    let tree::ExprKind::Lambda(lambda) = &value.kind else {
        return None;
    };

    match lambda.params.as_slice() {
        [name] => Some((&name.text, &lambda.value)),
        _ => None,
    }
}
