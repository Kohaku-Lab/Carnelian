//! Asking an iterator for one value, or closing it without asking for another.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Iteration};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `next(g)` or `next(g, default)`. The default is an ordinary eager argument.
    pub fn next_item(&mut self, args: &[tree::Arg], span: Span) -> (ExprKind, Type) {
        if !(1..=2).contains(&args.len()) || args.iter().any(|a| a.name.is_some()) {
            self.wrong(Kind::Type, span, "write next(iterator) or next(iterator, default)");
            return self.broken();
        }

        let of = self.value(&args[0].value);
        let Type::Iterator(one) = &of.ty else {
            self.wrong(
                Kind::Type,
                of.span,
                "next needs an iterator; use a function with -> yield T",
            );
            return self.broken();
        };

        let item = one.gives.clone();
        let mut ty = item.held().clone();
        let mut values = vec![of];
        let action = match args.get(1) {
            None => Iteration::Next,
            Some(arg) if matches!(arg.value.kind, tree::ExprKind::None) => {
                ty = ty.or_none();
                Iteration::Optional
            }

            Some(arg) => {
                values.push(self.expected(&arg.value, &item, |given| {
                    format!("the default is {given}, not {ty}")
                }));
                Iteration::Default
            }
        };
        self.iterating(action, values, ty, span)
    }

    /// A new position requires a new call, not a copy of the iterator.
    pub fn check_iterator_copy(&mut self, ty: &Type, span: Span) {
        if ty.has(&|part| matches!(part, Type::Iterator(_))) {
            let message = "an iterator cannot be cloned; call its factory again";
            self.wrong(Kind::Type, span, message);
        }
    }

    /// A change in error representation keeps the position and the item type.
    pub fn widen_iterator(&self, value: Expr, wanted: &Type) -> Expr {
        let (Type::Iterator(from), Type::Iterator(to)) = (&value.ty, wanted) else { return value };
        if from.gives != to.gives || !from.raises.iter().all(|e| to.raises.contains(e)) {
            return value;
        }

        let span = value.span;
        let kind = ExprKind::Iterate(Iteration::Widen, vec![value]);
        Expr { kind, ty: wanted.clone(), span }
    }

    /// The sole method that ends a walk explicitly.
    pub fn iterator_method(
        &mut self,
        of: Expr,
        name: &tree::Name,
        written: Written,
    ) -> (ExprKind, Type) {
        if name.text == "close" && written.args.is_empty() {
            return self.iterating(Iteration::Close, vec![of], Type::None, written.call.span);
        }
        let message = if name.text == "send" {
            "a yield takes no input; pass a callback instead"
        } else {
            "use next(iterator) or iterator.close()"
        };
        self.wrong(Kind::Type, name.span, message);
        self.broken()
    }

    /// Both advancing and closing may deliver an error from the producer.
    pub fn iterating(
        &mut self,
        action: Iteration,
        args: Vec<Expr>,
        ty: Type,
        span: Span,
    ) -> (ExprKind, Type) {
        let Type::Iterator(one) = &args[0].ty else { return self.broken() };
        let errors = one.raises.clone();
        self.change_by_call(&args[0], span);
        let kind = ExprKind::Iterate(action, args);
        if errors.is_empty() {
            return (kind, ty);
        }
        let written =
            if action == Iteration::Close { "iterator.close()" } else { "next(iterator)" };
        self.handled(Expr { kind, ty, span }, &errors, written)
    }
}
