//! Lists and dicts with whole collections among their entries.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Checks each part in order against the collection type known so far.
    pub fn expanded(
        &mut self,
        dict: bool,
        parts: &[(bool, tree::Expr)],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let fits =
            |ty: &Type| matches!((dict, ty), (true, Type::Dict(..)) | (false, Type::List(_)));
        let mut ty = wanted.filter(|ty| fits(ty)).cloned();
        let mut checked: Vec<Expr> = Vec::new();

        for (star, part) in parts {
            if *star && is_empty(part, dict) {
                continue;
            }
            let value = if *star && !dict && !matches!(part.kind, tree::ExprKind::List(_)) {
                self.as_list(part)
            } else {
                self.value_as(part, ty.as_ref())
            };

            if value.ty == Type::Broken || !dict && !fits(&value.ty) {
                continue;
            }
            if !fits(&value.ty) {
                let message = format!("`**` needs a dict, and this is {}", value.ty);
                self.wrong_type(value.span, message, "give a dict", "**entries".to_owned());
                continue;
            }

            let needed = ty.get_or_insert_with(|| value.ty.clone());
            if *needed != value.ty {
                let message = format!("this collection is {needed}, but this part is {}", value.ty);
                self.wrong_type(value.span, message, "use the same type", needed.to_string());
            }
            checked.push(value);
        }

        self.spread_type(dict, ty, checked, span)
    }

    /// The result type, or a repair for a collection with no items to learn it from.
    fn spread_type(
        &mut self,
        dict: bool,
        ty: Option<Type>,
        checked: Vec<Expr>,
        span: Span,
    ) -> (ExprKind, Type) {
        match ty {
            Some(ty) if checked.is_empty() => {
                (if dict { ExprKind::Dict(vec![]) } else { ExprKind::List(vec![]) }, ty)
            }
            Some(ty) => (ExprKind::Spread(checked), ty),

            None => {
                let eg = if dict { "d: dict[str, int] = {}" } else { "xs: list[int] = []" };
                self.wrong_type(
                    span,
                    "nothing says what this collection holds".to_owned(),
                    "say its type",
                    eg.to_owned(),
                );
                self.broken()
            }
        }
    }
}

/// An empty literal of the kind being built.
fn is_empty(part: &tree::Expr, dict: bool) -> bool {
    match &part.kind {
        tree::ExprKind::List(items) => !dict && items.is_empty(),
        tree::ExprKind::Dict(entries) => dict && entries.is_empty(),
        _ => false,
    }
}
