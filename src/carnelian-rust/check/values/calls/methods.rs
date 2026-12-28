//! Methods of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::arguments::many;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// `of.name(args)`.
    pub fn method(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> (ExprKind, Type) {
        let written = write_value(of);
        let of = self.value(of);

        match Method::named(&of.ty, &name.text) {
            Some(Method::Sort) => self.sort(of, &written, args, name.span),
            Some(Method::Strip) => (self.method_alone(Method::Strip, of, args, name), Type::Str),
            None => {
                self.no_attribute(&of, name);
                self.not_called(args)
            }
        }
    }

    /// A method that takes nothing.
    fn method_alone(
        &mut self,
        method: Method,
        of: Expr,
        args: &[tree::Arg],
        name: &tree::Name,
    ) -> ExprKind {
        if !args.is_empty() {
            let message = format!("`{}` takes nothing, and gets {}", name.text, many(args.len()));
            self.wrong(Kind::Type, name.span, message);
            self.not_called(args);
        }

        ExprKind::Method { method, of: Box::new(of), args: Vec::new() }
    }
}
