//! Lists and dicts with whole collections among their entries.

use crate::check::checker::Checker;
use crate::program::{Comparison, Expr, ExprKind, Logic, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// The fields at fixed positions of a name, with `None` treated as a value.
pub(super) fn projections(name: Expr, parts: &[Type]) -> Vec<Expr> {
    let span = name.span;
    parts
        .iter()
        .enumerate()
        .map(|(at, ty)| {
            let kind = match ty {
                Type::None => ExprKind::Nothing,
                _ => ExprKind::Part { of: Box::new(name.clone()), at },
            };
            Expr { kind, ty: ty.clone(), span }
        })
        .collect()
}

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
                self.read_items(part, ty.as_ref())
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

    /// All operands are evaluated exactly once, before examining any of their fields.
    pub(super) fn with_tuple_slots(&self, waiting: Vec<(VarId, Expr)>, mut body: Expr) -> Expr {
        for (var, value) in waiting.into_iter().rev() {
            let (ty, span) = (body.ty.clone(), body.span);
            let kind = ExprKind::Hold { var, value: Box::new(value), body: Box::new(body) };
            body = Expr { kind, ty, span };
        }
        body
    }

    /// A one-pass read of a tuple shares the element checks of a list literal.
    pub fn sequence(&mut self, value: Expr) -> Expr {
        self.sequence_as(value, None)
    }

    /// Fixed items are fitted to their destination just like those of a list literal.
    pub fn sequence_as(&mut self, value: Expr, wanted: Option<&Type>) -> Expr {
        let Type::Tuple(types) = &value.ty else { return value };
        let span = value.span;
        let mut waiting = Vec::new();
        let parts = match value.kind {
            ExprKind::Tuple(items) => items,
            ExprKind::Local(_) => projections(value.clone(), types),
            _ => self.tuple_slots(value, &mut waiting),
        };

        let source = self.own_source.clone();
        let written = || {
            let text = source.text.get(span.start..span.end).unwrap_or("items");
            text.strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .map_or_else(|| format!("*{text}"), str::to_owned)
        };
        let (kind, ty) = self.list_of(parts, super::lists::item_of(wanted), span, written);
        let ExprKind::List(items) = kind else { return self.broken_at(span) };
        let kind = ExprKind::Fixed(items);
        let body = Expr { kind, ty, span };
        self.with_tuple_slots(waiting, body)
    }

    /// Compare the fields of an already evaluated text tuple without copying its strings.
    pub fn compare_fields(&mut self, of: &Expr, item: &Expr) -> Option<ExprKind> {
        let ExprKind::Fixed(parts) = &of.kind else { return None };
        let field = |part: &Expr| matches!(&part.kind, ExprKind::Part { of, .. } if matches!(of.kind, ExprKind::Local(_)));
        let texts = matches!(&of.ty, Type::List(ty) if **ty == Type::Str);
        if !texts || item.ty != Type::Str || !parts.iter().all(field) {
            return None;
        }

        let span = of.span;
        let (kind, _) = self.once("item", item.clone(), |c, item| {
            let check = |part: &Expr| {
                let kind = c.compare(Comparison::Equal, part.clone(), item.clone(), span);
                Expr { kind, ty: Type::Bool, span }
            };

            let either = |a, b| {
                let kind = ExprKind::Logic { op: Logic::Or, left: Box::new(a), right: Box::new(b) };
                Expr { kind, ty: Type::Bool, span }
            };
            parts.iter().map(check).reduce(either).expect("nonempty tuple")
        });
        Some(kind)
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
