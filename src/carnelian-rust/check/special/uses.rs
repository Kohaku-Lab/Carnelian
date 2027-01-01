//! Where the language calls such a method.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::{with_types, SELF};
use crate::check::values::opened;
use crate::diagnostics::{Diagnostic, Kind};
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
        if let Type::Class(_, types) = &of.ty {
            self.copies_receiver(&(Some(class.clone()), name.to_owned()), types, span);
        }

        let args = args.into_iter().zip(&head.params).map(|(arg, param)| {
            let arg = self.fit(arg, &param.ty);
            if !param.ty.takes(&arg.ty) {
                let message = format!("`{name}` takes {} here, and this is {}", param.ty, arg.ty);
                self.wrong(Kind::Type, arg.span, message);
            }
            opened(arg, param.is_open, matches!(param.ty, Type::Maybe(_)))
        });
        let args: Vec<Expr> = args.collect();

        let changes = head.receiver == Some(Mode::Mutable);
        if changes && self.method_receiver(of, &head.gives) {
            self.change_by_call(of, of.span);
        }

        let is_length = name == "__len__";
        let (name, of) = (name.to_owned(), Box::new(of.clone()));
        let kind = ExprKind::CallMethod {
            is_async: false,
            class,
            name,
            of,
            changes,

            types: Vec::new(),
            args,
            lent: None,
            gives_own: head.gives_own.clone(),
        };
        let call = Expr { kind, ty: head.gives.clone(), span };

        if !is_length {
            return Some(call);
        }
        let function = crate::types::builtins::Function::Len;
        let kind = ExprKind::Builtin { function, args: vec![call] };
        Some(Expr { kind, ty: head.gives, span })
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

            Comparison::LessOrEqual if self.method_of(&left.ty, "__le__").is_some() => {
                self.special(left, "__le__", vec![right.clone()], span).map(|one| one.kind)
            }
            Comparison::GreaterOrEqual
                if self.method_of(&left.ty, "__le__").is_some()
                    && (!left.does_something() || !right.does_something()) =>
            {
                self.special(right, "__le__", vec![left.clone()], span).map(|one| one.kind)
            }

            Comparison::Greater | Comparison::LessOrEqual | Comparison::GreaterOrEqual => {
                self.no_such_comparison(op, left, span)
            }

            _ => None,
        }
    }

    /// Says how to write a comparison that no method of the class does.
    fn no_such_comparison(&mut self, op: Comparison, left: &Expr, span: Span) -> Option<ExprKind> {
        let has_more = self.method_of(&left.ty, "__le__").is_some();
        if !has_more {
            self.method_of(&left.ty, "__lt__")?;
        }

        // Both sides do something, so nobody can turn them around.
        if op == Comparison::Greater || has_more {
            let message = "what is on both sides does something, and the right one would be first";
            let write = "first = ...".to_owned();
            self.wrong_type(span, message.to_owned(), "do one of them on a line before", write);
            return Some(ExprKind::Broken);
        }

        let message = format!("`__lt__` says what `<` means, and not what `{}` does", op.mark());
        let write = if op == Comparison::LessOrEqual { "not b < a" } else { "not a < b" };
        let head = format!("def __le__(self, other: {}) -> bool:", left.ty);
        let wrong = Diagnostic::new(Kind::Type, span, message);
        self.found.push(wrong.or("say it in the class", head).or("say it by `<`", write));
        Some(ExprKind::Broken)
    }
}
