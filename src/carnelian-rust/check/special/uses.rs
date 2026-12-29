//! Where the language calls such a method.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::{with_types, SELF};
use crate::check::values::{fitted, opened};
use crate::diagnostics::Kind;
use crate::program::{Comparison, Expr, ExprKind, Mode};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// What a method with this name takes and gives, if values of this type have one.
    pub fn method_of(&self, ty: &Type, name: &str) -> Option<Head> {
        let find = |of: &str| self.methods.get(&(of.to_owned(), name.to_owned())).cloned();

        // What a trait calls `Self` is the type at hand.
        let me = |head: &Head| with_types(head, &[(SELF.to_owned(), ty.clone())].into());

        match ty {
            Type::Param(one) => one.traits.iter().find_map(|of| find(of)).map(|head| me(&head)),
            Type::Class(of, args) => {
                let head = find(&self.owner_of(ty, name))?;
                Some(me(&self.of_class(of, args, &head)))
            }
            ty => find(&self.owner_of(ty, name)).map(|head| me(&head)),
        }
    }

    /// `of.name(args)`, where the values are there already. Gives nothing when `of` has no such method.
    pub fn special(&mut self, of: &Expr, name: &str, args: Vec<Expr>, span: Span) -> Option<Expr> {
        let head = self.method_of(&of.ty, name)?;
        let class = self.owner_of(&of.ty, name);
        let key = (Some(class.clone()), name.to_owned());

        let args = args.into_iter().zip(&head.params).map(|(arg, param)| {
            let arg = self.as_any(fitted(arg, &param.ty), &param.ty);
            if !param.ty.takes(&arg.ty) {
                let message = format!("`{name}` takes {} here, and this is {}", param.ty, arg.ty);
                self.wrong(Kind::Type, arg.span, message);
            }
            opened(arg, param.is_open)
        });
        let args: Vec<Expr> = args.collect();

        let changes = head.receiver == Some(Mode::Mutable);
        let mut object = of.clone();
        if changes && self.need_place(of) {
            self.change_by_call(&key, of, "this", of.span);
            object.kind = ExprKind::Lend(Box::new(of.clone()));
        }
        let all: Vec<&Expr> = std::iter::once(&object).chain(&args).collect();
        self.call_effects(&key, &all, &head.gives, span);

        let (name, of) = (name.to_owned(), Box::new(of.clone()));
        let kind = ExprKind::CallMethod { class, name, of, changes, types: Vec::new(), args };
        Some(Expr { kind, ty: head.gives.clone(), span })
    }

    /// A comparison that a class does itself, if it does.
    pub fn compared_by(
        &mut self,
        op: Comparison,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> Option<ExprKind> {
        let not = |one: Expr| ExprKind::Not(Box::new(one));

        match op {
            Comparison::Equal => {
                self.special(left, "__eq__", vec![right.clone()], span).map(|one| one.kind)
            }
            Comparison::Differs => self.special(left, "__eq__", vec![right.clone()], span).map(not),
            Comparison::Less => {
                self.special(left, "__lt__", vec![right.clone()], span).map(|one| one.kind)
            }

            // The other way around, which is all the same when working them out does nothing else.
            Comparison::Greater if !left.does_something() || !right.does_something() => {
                self.special(right, "__lt__", vec![left.clone()], span).map(|one| one.kind)
            }

            Comparison::Greater | Comparison::LessOrEqual | Comparison::GreaterOrEqual => {
                self.method_of(&left.ty, "__lt__")?;
                let message =
                    format!("`__lt__` says what `<` means, and not what `{}` does", op.mark());
                let write = match op {
                    Comparison::LessOrEqual => "not b < a",
                    Comparison::GreaterOrEqual => "not a < b",
                    _ => "b < a",
                };
                self.wrong_type(span, message, "say it by `<`", write.to_owned());
                Some(ExprKind::Broken)
            }

            _ => None,
        }
    }
}
