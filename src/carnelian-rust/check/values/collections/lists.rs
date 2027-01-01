//! Lists that are written out, and what a list holds.

use crate::check::checker::Checker;
use crate::check::values::{stored_numbers, unsigned_word};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::Type;

/// A common storage type need not convert a full unsigned word to a signed one.
fn stored_together(items: Vec<Expr>) -> Vec<Expr> {
    if let Some(width) = items.first().and_then(unsigned_word) {
        if items.iter().all(|one| unsigned_word(one) == Some(width)) {
            return items.into_iter().map(stored_numbers).collect();
        }
    }
    if shared_union(&items) {
        return items.into_iter().map(Expr::whole_union).collect();
    }
    items
}

impl Checker {
    /// `[a, b]`.
    pub fn list(
        &mut self,
        items: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = item_of(wanted);
        let made = self.nearby_items(items, wanted);
        let written = || items.iter().map(write_value).collect::<Vec<_>>().join(", ");
        self.list_of(made, wanted, span, written)
    }

    /// Empty containers can take their type from a neighbor in a sequence.
    pub(super) fn nearby_items(
        &mut self,
        items: &[tree::Expr],
        wanted: Option<&Type>,
    ) -> Vec<Expr> {
        let first = items.iter().position(|one| !is_empty(one)).unwrap_or_default();
        let (early, others) = items.split_at(first);

        // An empty one holds what another one holds.
        let mut said: Vec<Expr> = Vec::new();
        for one in others {
            let near = said.last().filter(|_| is_empty(one)).map(|one| one.ty.clone());
            said.push(self.element_value(one, wanted.or(near.as_ref())));
        }
        let near = said.first().map(|one| one.ty.clone());
        let early = early.iter().map(|one| self.element_value(one, wanted.or(near.as_ref())));
        early.collect::<Vec<Expr>>().into_iter().chain(said).collect()
    }

    /// One common element type for both a new list and a fixed group read as a sequence.
    pub(super) fn list_of(
        &mut self,
        mut made: Vec<Expr>,
        wanted: Option<&Type>,
        span: Span,
        written: impl FnOnce() -> String,
    ) -> (ExprKind, Type) {
        if self.missing_value(&made, "list") {
            return self.broken();
        }
        if wanted.is_none() {
            made = stored_together(made);
        }

        let Some(item) = wanted.cloned().or_else(|| self.common(&made)) else {
            let message = "nothing says what this list holds".to_owned();
            self.wrong_type(span, message, "say it with the name", "xs: list[int] = []".to_owned());
            return (ExprKind::Broken, Type::List(Box::new(Type::Broken)));
        };

        if wanted.is_none()
            && made.iter().any(|one| one.ty != item)
            && !made.iter().all(|one| one.ty.is_number())
        {
            let mut types: Vec<_> = made.iter().map(|one| &one.ty).collect();
            types.sort();
            types.dedup();

            if types.iter().all(|ty| {
                matches!(ty, Type::Str | Type::Int | Type::Float | Type::Bytes | Type::Bool)
            }) {
                let kinds = types.iter().map(|ty| ty.to_string()).collect::<Vec<_>>().join(" | ");
                let values = written();
                let write = format!("xs: list[{kinds}] = [{values}]");
                self.wrong_type(span, "this list mixes types".to_owned(), "say which ones", write);
                return self.broken();
            }
        }

        let items = made.into_iter().map(|one| self.item(one, &item)).collect();
        (ExprKind::List(items), Type::List(Box::new(item)))
    }

    /// The type for all of these: what holds each of them, or the class that each is a kind of.
    pub fn common(&self, items: &[Expr]) -> Option<Type> {
        let ty = common(items)?;
        let present = items.iter().filter(|one| !matches!(one.kind, ExprKind::Nothing));
        let class = present.map(|one| Some(one.ty.bare().clone()));
        let class = class.reduce(|one, other| self.class_of_both(&one?, &other?)).flatten();
        Some(match (class, &ty) {
            (Some(class), Type::Maybe(_)) => class.or_none(),
            (Some(class), Type::Class(..)) => class,
            _ => ty,
        })
    }

    /// A call that returns nothing cannot supply a collection item.
    pub fn missing_value(&mut self, items: &[Expr], kind: &str) -> bool {
        let missing = |one: &&Expr| one.ty == Type::None && !matches!(one.kind, ExprKind::Nothing);
        let Some(one) = items.iter().find(missing) else {
            return !items.is_empty() && items.iter().all(|item| item.ty == Type::Broken);
        };
        self.wrong(Kind::Type, one.span, format!("this gives nothing, and a {kind} holds values"));
        true
    }

    /// A value as an item of a list that holds `wanted`.
    pub fn item(&mut self, value: Expr, wanted: &Type) -> Expr {
        let value = self.fit(value, wanted);

        let message = if value.ty == Type::None && *wanted != Type::Broken {
            "this gives nothing, and a list holds values".to_owned()
        } else if !wanted.takes(&value.ty) {
            let numbers = self.numbers;

            self.differs(&value, wanted, |given| {
                format!(
                    "the list holds {}, and this is {}",
                    numbers.shown(wanted),
                    numbers.shown(given)
                )
            });
            return self.broken_at(value.span);
        } else {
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

/// Whether differently narrowed items have the same declared union type.
fn shared_union(items: &[Expr]) -> bool {
    let Some(first) = items.first() else { return false };
    if items.iter().all(|item| item.ty == first.ty) {
        return false;
    }
    let mut types = items.iter().map(|item| match &item.kind {
        ExprKind::Known(inner) if inner.ty.union().is_some() => &inner.ty,
        _ => &item.ty,
    });
    let ty = types.next().unwrap();
    ty.union().is_some() && types.all(|other| other == ty)
}

/// Whether a value is written as an empty list or dict.
pub(super) fn is_empty(one: &tree::Expr) -> bool {
    match &one.kind {
        tree::ExprKind::List(items) => items.is_empty(),
        tree::ExprKind::Dict(entries) => entries.is_empty(),
        _ => false,
    }
}

/// What a list of type `list` holds.
pub fn item_of(list: Option<&Type>) -> Option<&Type> {
    match list {
        Some(Type::List(item)) => Some(item),
        _ => None,
    }
}

/// The common type, including numeric promotion and optional items.
fn common(items: &[Expr]) -> Option<Type> {
    let present = || items.iter().filter(|one| !matches!(one.kind, ExprKind::Nothing));
    let Some(first) = present().next() else { return items.first().map(|one| one.ty.clone()) };
    let mut ty = first.ty.clone();
    if present().all(|one| one.ty.bare().is_number()) {
        if present().any(|one| *one.ty.bare() == Type::Float) {
            ty = Type::Float;
        } else if present().any(|one| *one.ty.bare() == Type::BigInt) {
            ty = Type::BigInt;
        }
    }

    let optional =
        |one: &Expr| matches!(one.kind, ExprKind::Nothing) || matches!(one.ty, Type::Maybe(_));
    if ty != Type::None && items.iter().any(optional) {
        ty = ty.or_none();
    }
    Some(ty)
}
