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
                self.list_items(part, true)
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

    /// A tuple used as a group of like items, evaluated at the point of expansion.
    pub(super) fn tuple_list(&mut self, source: Expr) -> Expr {
        let span = source.span;
        let mut waiting = Vec::new();
        let parts = self.tuple_slots(source, &mut waiting);
        let Some((var, source)) = waiting.pop() else { return self.broken_at(span) };
        let Some(first) = parts.first() else {
            self.wrong(crate::diagnostics::Kind::Type, span, "an empty tuple has no item type");
            return self.broken_at(span);
        };

        if let Some(other) = parts.iter().find(|part| part.ty != first.ty) {
            let why = format!("this expansion mixes {} and {}", first.ty, other.ty);
            self.wrong_type(span, why, "use one item type", first.ty.to_string());
            return self.broken_at(span);
        }
        let ty = Type::List(Box::new(first.ty.clone()));
        let body = Box::new(Expr { kind: ExprKind::List(parts), ty: ty.clone(), span });
        let kind = ExprKind::Hold { var, value: Box::new(source), body };
        Expr { kind, ty, span }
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
