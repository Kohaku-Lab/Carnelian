//! What is called.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// A call.
    pub fn call(&mut self, call: &tree::Expr) -> (ExprKind, Type) {
        let tree::ExprKind::Call { callee, args } = &call.kind else {
            return self.broken();
        };

        let name = match &callee.kind {
            tree::ExprKind::Name(name) => name,
            tree::ExprKind::Attribute { of, name } => return self.method(of, name, args),

            _ => {
                self.wrong(Kind::Type, callee.span, "only a function can be called");
                return self.not_called(args);
            }
        };

        if self.names.contains_key(name) {
            let message = format!("`{name}` is a value here, and only a function can be called");
            self.wrong(Kind::Type, callee.span, message);
            return self.not_called(args);
        }

        if let Some(head) = self.heads.get(name).cloned() {
            return self.call_of(name, &head, args, call);
        }
        match Function::named(name) {
            Some(function) => self.builtin(function, args, call),
            None => {
                self.no_function(name, callee.span);
                self.not_called(args)
            }
        }
    }

    /// A call of a function or a class of this module.
    fn call_of(
        &mut self,
        name: &str,
        head: &Head,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let is_raising = std::mem::take(&mut self.is_raising);
        if head.is_error && !is_raising {
            let message = format!("a `{name}` can only be made to be raised");
            self.wrong(Kind::Type, call.span, message);
        }

        let span = call.span;
        let (args, waiting) = self.arguments(name, head, args, span);
        let (name, ty) = (name.to_owned(), head.gives.clone());
        let mut kind = if head.is_class {
            args.iter().for_each(|arg| self.keep(arg, &format!("in a `{name}`")));
            ExprKind::Make { class: name, args }
        } else {
            self.keep_args(&name, &args, &ty);
            ExprKind::Call { function: name, args }
        };

        if !head.raises.is_empty() {
            let made = Expr { kind, ty: ty.clone(), span };
            (kind, _) = self.handled(made, &head.raises, &write_value(call));
        }

        // Arguments that were written in another order are worked out in that order.
        let call = waiting.into_iter().rev().fold(kind, |kind, (var, value)| {
            let body = Box::new(Expr { kind, ty: ty.clone(), span });
            ExprKind::Hold { var, value: Box::new(value), body }
        });
        (call, ty)
    }

    /// Says that there is no function with this name.
    fn no_function(&mut self, name: &str, span: Span) {
        let known: Vec<String> = self.heads.keys().cloned().collect();
        let builtins = Function::ALL.iter().map(|(name, _)| *name);
        let names = known.iter().map(String::as_str).chain(builtins);

        self.unknown(span, format!("there is no function `{name}`"), name, names);
    }

    /// The result of a call that cannot be made. What is wrong with its arguments is still said.
    pub fn not_called(&mut self, args: &[tree::Arg]) -> (ExprKind, Type) {
        for arg in args {
            if !matches!(arg.value.kind, tree::ExprKind::Lambda(_)) {
                self.value(&arg.value);
            }
        }
        self.broken()
    }
}
