//! Minima and maxima with an optional default and key.

use crate::check::checker::Checker;
use crate::check::values::calls::sorting::wrap_held;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Checks the keyword arguments to min and max.
    pub(super) fn best_options(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let named = |arg: &tree::Arg, key: &str| arg.name.as_ref().is_some_and(|n| n.text == key);
        if !args.iter().any(|arg| named(arg, "default"))
            && args.last().is_some_and(|arg| named(arg, "key"))
        {
            return self.best_by(function, args, call);
        }

        let default = args.iter().find(|arg| named(arg, "default"));
        let key = args.iter().find(|arg| named(arg, "key"));
        let valid = args[0].name.is_none() && args.len() == 2 + usize::from(key.is_some());
        let Some(default) = default.filter(|_| valid) else {
            let message = format!("`{}` takes one iterable with `default`", function.name());
            let write = format!("{}(xs, default=...)", function.name());
            self.wrong_type(call.span, message, "how it is written", write);
            return self.not_called(args);
        };

        let empty = matches!(&args[0].value.kind, tree::ExprKind::List(items) if items.is_empty());
        if empty && !matches!(default.value.kind, tree::ExprKind::None) {
            let value = self.value(&default.value);
            let ty = Type::List(Box::new(value.ty.clone()));
            let list = self.value_as(&args[0].value, Some(&ty));
            return self.best_or(function, list, key, value, call.span);
        }
        let list = self.as_list(&args[0].value);
        let ty = self.need_list(&list, "one value alone has to be");
        let wanted =
            if matches!(default.value.kind, tree::ExprKind::None) { ty.or_none() } else { ty };
        let value = self.expected(&default.value, &wanted, |ty| {
            format!("the default needs to be {wanted}, not {ty}")
        });
        self.best_or(function, list, key, value, call.span)
    }

    /// Evaluates the source and the fallback once each, even if the list is nonempty.
    fn best_or(
        &mut self,
        function: Function,
        list: Expr,
        key: Option<&tree::Arg>,
        default: Expr,
        span: Span,
    ) -> (ExprKind, Type) {
        self.once("items", list, |checker, items| {
            let (kind, ty) = checker.once("otherwise", default, |checker, no| {
                let condition = Box::new(checker.truth(items.clone()));
                let keys = key.map_or(&[][..], std::slice::from_ref);
                let (mut sort, held) = checker.order(items, keys, span);
                let made = |kind, ty| Expr { kind, ty, span };
                if function == Function::Max {
                    sort.reverse = Some(made(ExprKind::Bool(true), Type::Bool));
                }

                let item = sort.ty.clone();
                let list = Type::List(Box::new(item.clone()));
                let of = Box::new(made(ExprKind::Sorted(Box::new(sort)), list));
                let at = Box::new(made(ExprKind::Int(0), Type::Int));
                let yes = made(ExprKind::Index { of, at }, item);
                let yes = if no.ty != yes.ty {
                    made(ExprKind::Some(Box::new(yes)), no.ty.clone())
                } else {
                    yes
                };

                let ty = no.ty.clone();
                let (yes, no) = (Box::new(yes), Box::new(no));
                wrap_held(made(ExprKind::Choice { condition, yes, no }, ty), held)
            });
            Expr { kind, ty, span }
        })
    }
}
