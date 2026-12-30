//! Several values side by side, and one of them.

use crate::check::checker::Checker;
use crate::check::values::atoms::number_of;
use crate::check::values::value::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// How many values a tuple may hold.
const MOST: usize = 8;

impl Checker {
    /// `(a, b)`.
    pub fn tuple(
        &mut self,
        parts: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        // Only what a crate leaves open is ever nothing at all.
        let is_of_crate = |ty: &Type| matches!(ty, Type::Param(one) if one.name.starts_with('~'));
        if parts.is_empty() && wanted.is_some_and(is_of_crate) {
            return (ExprKind::Tuple(Vec::new()), Type::Tuple(Vec::new()));
        }
        if parts.is_empty() {
            self.wrong(Kind::Type, span, "a tuple holds at least one value");
            return self.broken();
        }

        self.fits_in_tuple(parts.len(), span);

        // Each part may know what it has to be.
        let wanted: Vec<Option<&Type>> = match wanted {
            Some(Type::Tuple(all)) if all.len() == parts.len() => all.iter().map(Some).collect(),
            _ => vec![None; parts.len()],
        };

        let parts = parts.iter().zip(wanted).map(|(part, wanted)| {
            let part = self.value_as(part, wanted);
            let part = fitted(part, wanted.unwrap_or(&Type::Broken));
            if part.ty == Type::None && !matches!(part.kind, ExprKind::Nothing) {
                self.wrong(Kind::Type, part.span, "this gives nothing, and a tuple holds values");
            }
            if part.ty.foreign().is_some() {
                self.can_keep(&part.ty.clone(), part.span);
            }
            part
        });

        let parts: Vec<Expr> = parts.collect();
        let ty = Type::Tuple(parts.iter().map(|part| part.ty.clone()).collect());
        (ExprKind::Tuple(parts), ty)
    }

    /// A stored tuple with its `None` slots fitted to the corresponding optional types.
    pub fn tuple_as(&self, value: Expr, wanted: &Type) -> Expr {
        let (Type::Tuple(parts), Type::Tuple(types)) = (&value.ty, wanted) else { return value };
        if !matches!(value.kind, ExprKind::Local(_)) || !parts.contains(&Type::None) {
            return value;
        }
        let fits = |(part, ty): (&Type, &Type)| {
            part == ty || *part == Type::None && matches!(ty, Type::Maybe(_))
        };
        if parts == types || parts.len() != types.len() || !parts.iter().zip(types).all(fits) {
            return value;
        }

        let span = value.span;
        let items = parts.iter().zip(types).enumerate().map(|(at, (part, ty))| {
            let kind = if *part == Type::None {
                ExprKind::Nothing
            } else {
                ExprKind::Part { of: Box::new(value.clone()), at }
            };
            Expr { kind, ty: ty.clone(), span }
        });
        Expr { kind: ExprKind::Tuple(items.collect()), ty: wanted.clone(), span }
    }

    /// `of[at]`, where `of` is a tuple with these parts.
    pub fn part_at(&mut self, of: Expr, parts: &[Type], at: &tree::Expr) -> (ExprKind, Type) {
        let (digits, is_behind) = match &at.kind {
            tree::ExprKind::Int(digits) => (digits, false),
            tree::ExprKind::Negate(inner) => match &inner.kind {
                tree::ExprKind::Int(digits) => (digits, true),
                _ => return self.no_part(at.span),
            },
            _ => return self.no_part(at.span),
        };

        let number = number_of(digits).and_then(|number| usize::try_from(number).ok());
        let number = number.unwrap_or(usize::MAX);
        let place = match is_behind {
            true => parts.len().checked_sub(number),
            false => Some(number),
        };

        match place.and_then(|at| Some((at, parts.get(at)?.clone()))) {
            Some((at, ty)) => (ExprKind::Part { of: Box::new(of), at }, ty),
            None => {
                let message = format!("this tuple holds {} values, and none there", parts.len());
                self.wrong(Kind::Type, at.span, message);
                self.broken()
            }
        }
    }

    /// Checks that a tuple does not hold more than anybody can tell apart.
    pub fn fits_in_tuple(&mut self, count: usize, span: Span) {
        if count > MOST {
            let message = format!("a tuple holds up to {MOST} values, and this would be {count}");
            self.wrong_type(span, message, "give them names", "class Name:".to_owned());
        }
    }

    /// Says that nobody knows which part of a tuple is meant.
    fn no_part(&mut self, span: Span) -> (ExprKind, Type) {
        let message = "the parts of a tuple have several types, so the number is written out";
        self.wrong_type(span, message.to_owned(), "give each a name", "a, b = pair".to_owned());
        self.broken()
    }
}
