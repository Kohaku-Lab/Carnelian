//! Sets, how they are written and how they are made of something else.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Comprehension, Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `{a, b}`.
    pub fn set(
        &mut self,
        items: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = match wanted {
            Some(Type::List(item)) if items.is_empty() && item.is_key() => Some(item.as_ref()),
            _ => item_of(wanted),
        };
        if items.iter().any(|item| matches!(item.kind, tree::ExprKind::Unpacked { .. })) {
            return self.set_expansion(items, wanted, span);
        }
        let items: Vec<Expr> = items.iter().map(|one| self.element_value(one, wanted)).collect();

        if self.missing_value(&items, "set") {
            return self.broken();
        }

        let Some(item) = wanted.cloned().or_else(|| self.common(&items)) else {
            let message = "nothing says what this set holds".to_owned();
            self.wrong_type(
                span,
                message,
                "say it with the name",
                "s: set[int] = set()".to_owned(),
            );
            return (ExprKind::Broken, Type::Set(Box::new(Type::Broken)));
        };
        self.need_key(&item, span);

        let items = items.into_iter().map(|one| self.in_set(one, &item)).collect();
        (ExprKind::Set(items), Type::Set(Box::new(item)))
    }

    /// A set display inserts every item in the same order as a list expansion.
    fn set_expansion(
        &mut self,
        items: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let parts: Vec<_> = items
            .iter()
            .map(|part| match &part.kind {
                tree::ExprKind::Unpacked { value, .. } => (true, (**value).clone()),
                _ => (
                    false,
                    tree::Expr { kind: tree::ExprKind::List(vec![part.clone()]), span: part.span },
                ),
            })
            .collect();

        let list = wanted.map(|ty| Type::List(Box::new(ty.clone())));
        let (kind, ty) = self.expanded(false, &parts, list.as_ref(), span);
        let Type::List(item) = ty else { return self.broken() };
        self.need_key(&item, span);

        let kind = if matches!(kind, ExprKind::List(_)) { ExprKind::Set(vec![]) } else { kind };
        (kind, Type::Set(item))
    }

    /// `{element for target in source if condition}`.
    pub fn set_comprehension(
        &mut self,
        one: &tree::Comprehension,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = item_of(wanted);
        let (each, element) = self.each(&one.each, span, |checker| {
            let element = checker.value_as(&one.element, wanted);
            let item = wanted.cloned().unwrap_or_else(|| element.ty.clone());
            checker.in_set(element, &item)
        });
        self.need_key(&element.ty, element.span);

        let ty = Type::Set(Box::new(element.ty.clone()));
        (ExprKind::SetComprehension(Box::new(Comprehension { together: false, element, each })), ty)
    }

    /// `set()` or `set(xs)`, which is always a new one.
    pub fn new_set(
        &mut self,
        args: &[tree::Arg],
        wanted: Option<&Type>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        match args {
            [] => self.set(&[], wanted, call.span),
            [tree::Arg { name: None, value }] => {
                if let tree::ExprKind::Generator(one) = &value.kind {
                    return self.set_comprehension(one, wanted, call.span);
                }

                let (source, part) = self.source(value);
                let (each, element) = self.every_item(source, &part, value.span);
                self.need_key(&element.ty, element.span);
                let ty = Type::Set(Box::new(element.ty.clone()));

                (
                    ExprKind::SetComprehension(Box::new(Comprehension {
                        together: false,
                        element,
                        each,
                    })),
                    ty,
                )
            }

            _ => {
                let message = "`set` takes one value, which is gone through".to_owned();
                self.wrong_type(call.span, message, "what it takes", "set(xs)".to_owned());
                self.not_called(args)
            }
        }
    }

    /// A value as one of a set that holds `wanted`.
    fn in_set(&mut self, value: Expr, wanted: &Type) -> Expr {
        let value = self.fit(value, wanted);
        if *wanted == Type::Broken || wanted.takes(&value.ty) && value.ty != Type::None {
            return value;
        }

        let message = if *wanted == Type::None {
            "a set needs a value here".to_owned()
        } else {
            format!("the set holds {wanted}, and this is {}", value.ty)
        };
        self.wrong(Kind::Type, value.span, message);
        self.broken_at(value.span)
    }
}

/// What a set of type `set` holds.
fn item_of(set: Option<&Type>) -> Option<&Type> {
    match set {
        Some(Type::Set(item)) => Some(item),
        _ => None,
    }
}
