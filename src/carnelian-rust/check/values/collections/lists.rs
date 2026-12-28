//! Lists that are written out, and what a list holds.

use crate::check::checker::Checker;
use crate::check::values::value::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `[a, b]`.
    pub fn list(
        &mut self,
        items: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = item_of(wanted);
        let items: Vec<Expr> = items.iter().map(|one| self.value_as(one, wanted)).collect();

        let Some(item) = wanted.cloned().or_else(|| common(&items)) else {
            let message = "nothing says what this list holds".to_owned();
            self.wrong_type(span, message, "say it with the name", "xs: list[int] = []".to_owned());
            return (ExprKind::Broken, Type::List(Box::new(Type::Broken)));
        };

        let items = items.into_iter().map(|one| self.item(one, &item)).collect();
        (ExprKind::List(items), Type::List(Box::new(item)))
    }

    /// A value as an item of a list that holds `wanted`.
    pub fn item(&mut self, value: Expr, wanted: &Type) -> Expr {
        let value = fitted(value, wanted);

        let message = if value.ty == Type::None {
            "this gives nothing, and a list holds values".to_owned()
        } else if !wanted.takes(&value.ty) {
            format!("the list holds {wanted}, and this is {}", value.ty)
        } else {
            self.hold(&value, "is also in another list");
            return value;
        };

        self.wrong(Kind::Type, value.span, message);
        self.broken_at(value.span)
    }

    /// What `of` holds. When it is no list, that is said; `what` needs one.
    pub fn need_list(&mut self, of: &Expr, what: &str) -> Type {
        match &of.ty {
            Type::List(item) => (**item).clone(),
            Type::Broken => Type::Broken,
            other => {
                self.wrong(Kind::Type, of.span, format!("{what} a list, and this is {other}"));
                Type::Broken
            }
        }
    }
}

/// What a list of type `list` holds.
pub fn item_of(list: Option<&Type>) -> Option<&Type> {
    match list {
        Some(Type::List(item)) => Some(item),
        _ => None,
    }
}

/// The type of all items: that of the first, or float where ints and floats stand together.
fn common(items: &[Expr]) -> Option<Type> {
    let numbers = items.iter().all(|one| one.ty.is_number());
    if numbers && items.iter().any(|one| one.ty == Type::Float) {
        return Some(Type::Float);
    }

    items.first().map(|one| one.ty.clone())
}
