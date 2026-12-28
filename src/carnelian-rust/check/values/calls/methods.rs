//! Functions and methods of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::arguments::many;
use crate::diagnostics::Kind;
use crate::program::ExprKind;
use crate::source::Span;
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
            None => {
                self.no_attribute(&of, name);
                self.not_called(args)
            }
        }
    }

    /// `len(of)`.
    pub fn len(&mut self, args: &[tree::Arg], span: Span) -> (ExprKind, Type) {
        let [tree::Arg { name: None, value }] = args else {
            let message = format!("`len` takes 1 value, and gets {}", many(args.len()));
            self.wrong_type(span, message, "what it takes", "len(xs)".to_owned());
            return self.not_called(args);
        };

        let of = self.value(value);
        if !matches!(of.ty, Type::List(_) | Type::Str | Type::Broken) {
            let message = format!("`len` counts a list or a str, and this is {}", of.ty);
            self.wrong(Kind::Type, of.span, message);
        }

        (ExprKind::Len(Box::new(of)), Type::Int)
    }
}
