//! Several values side by side, and one of them.

use super::spreads::projections;
use crate::check::checker::Checker;
use crate::check::values::atoms::number_of;
use crate::check::values::{stored_numbers, unsigned_word};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, VarId};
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
            self.wrong(Kind::Type, span, "empty tuples `()` are not supported yet");
            return self.broken();
        }

        if parts.iter().any(|p| matches!(p.kind, tree::ExprKind::Unpacked { .. })) {
            return self.tuple_expansion(parts, wanted, span);
        }
        self.fits_in_tuple(parts.len(), span);

        // Each part may know what it has to be.
        let wanted: Vec<Option<&Type>> = match wanted {
            Some(Type::Tuple(all)) if all.len() == parts.len() => all.iter().map(Some).collect(),
            Some(Type::List(item)) => vec![Some(item.as_ref()); parts.len()],
            _ => vec![None; parts.len()],
        };

        let values =
            if wanted.iter().all(Option::is_none) && parts.iter().any(super::lists::is_empty) {
                self.nearby_items(parts, None)
            } else {
                parts.iter().zip(&wanted).map(|(p, t)| self.element_value(p, *t)).collect()
            };

        let parts = values.into_iter().zip(wanted).map(|(part, wanted)| {
            if wanted.is_none() && unsigned_word(&part).is_some() {
                return stored_numbers(part);
            }
            let part = self.fit(part, wanted.unwrap_or(&Type::Broken));
            if part.ty.foreign().is_some() {
                self.can_keep(&part.ty.clone(), part.span);
            }
            part
        });

        let parts: Vec<Expr> = parts.collect();
        if self.missing_value(&parts, "tuple") {
            return self.broken();
        }
        let ty = Type::Tuple(parts.iter().map(|part| part.ty.clone()).collect());
        (ExprKind::Tuple(parts), ty)
    }

    /// The projections of a tuple evaluated once at its written position.
    pub fn tuple_slots(&mut self, source: Expr, waiting: &mut Vec<(VarId, Expr)>) -> Vec<Expr> {
        let span = source.span;
        let Type::Tuple(parts) = &source.ty else {
            if source.ty != Type::Broken {
                let message =
                    format!("`*` needs a known number of items here, but this is {}", source.ty);
                self.wrong_type(span, message, "give a tuple", "pair = (a, b)".into());
            }
            return Vec::new();
        };

        let var = self.variable("items", source.ty.clone(), Role::Waiting, span);
        let values = projections(self.local(var, span), parts);
        waiting.push((var, source));
        values
    }

    /// Static positional expansion for a call. Bind each projected slot for the normal argument checker.
    pub fn positional_slots(
        &mut self,
        args: &mut Vec<tree::Arg>,
        head: &crate::check::checker::Head,
        name: &str,
        span: Span,
    ) -> Vec<(usize, VarId, Expr)> {
        let count = head.params.iter().take_while(|p| p.passing == tree::Passing::Either).count();
        let collects = head.params.iter().any(|p| p.passing == tree::Passing::Args);
        let mut waiting = Vec::new();
        let mut at = 0;

        while at < args.len() {
            if at >= count && collects {
                break;
            }
            let tree::ExprKind::Unpacked { dict: false, value } = &args[at].value.kind else {
                at += 1;
                continue;
            };

            let place = value.span;
            let source = self.value(value);
            if !matches!(source.ty, Type::Tuple(_)) {
                at += 1;
                continue;
            }

            let mut held = vec![];
            let slots = self.tuple_slots(source, &mut held);
            let Some((var, source)) = held.pop() else {
                at += 1;
                continue;
            };
            waiting.push((at, var, source));
            let n = slots.len();

            let items = slots.into_iter().enumerate().map(|(index, part)| {
                let text = format!("spread.{var}.item{index}");
                self.name_place(&tree::Name { text: text.clone(), span: place }, part);
                let value = tree::Expr { kind: tree::ExprKind::Name(text), span: place };
                tree::Arg { name: None, value }
            });
            args.splice(at..=at, items);
            at += n;
        }

        if !waiting.is_empty() && !collects && args.iter().all(|arg| arg.name.is_none()) {
            let required = head.params[..count].iter().filter(|p| p.default.is_none()).count();
            self.expanded_count(name, span, required, count, args.len());
        }
        waiting
    }

    /// Report the difference in arity after expanding a statically known tuple.
    fn expanded_count(&mut self, name: &str, span: Span, least: usize, most: usize, n: usize) {
        if (least..=most).contains(&n) {
            return;
        }
        let (delta, why) = if n > most { (n - most, "too many") } else { (least - n, "too few") };
        let word = if delta == 1 { "argument" } else { "arguments" };
        self.wrong(
            Kind::Type,
            span,
            format!("`{name}` gets {delta} {why} positional {word} after expansion"),
        );
    }

    /// A tuple with each expansion evaluated between its surrounding elements.
    fn tuple_expansion(
        &mut self,
        parts: &[tree::Expr],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let mut waiting = Vec::new();
        let mut values = Vec::new();
        for part in parts {
            if let tree::ExprKind::Unpacked { value, .. } = &part.kind {
                let source = self.value(value);
                let slots = self.tuple_slots(source, &mut waiting);
                values.extend(slots);
            } else {
                let expected = match wanted {
                    Some(Type::Tuple(types)) => types.get(values.len()),
                    _ => None,
                };

                let value = self.value_as(part, expected);
                let value = self.fit(value, expected.unwrap_or(&Type::Broken));
                let var = self.variable("item", value.ty.clone(), Role::Waiting, part.span);
                waiting.push((var, value));
                values.push(self.local(var, part.span));
            }
        }

        self.tuple_from_slots(values, waiting, span)
    }

    /// `left + right` keeps all fields in their original order and types.
    pub fn joined_tuple(&mut self, left: Expr, right: Expr, span: Span) -> (ExprKind, Type) {
        let mut waiting = Vec::new();
        let mut fields = self.tuple_slots(left, &mut waiting);
        fields.extend(self.tuple_slots(right, &mut waiting));
        self.tuple_from_slots(fields, waiting, span)
    }

    /// A tuple of selected parts, with its sources bound in evaluation order.
    pub(super) fn tuple_from_slots(
        &mut self,
        values: Vec<Expr>,
        waiting: Vec<(VarId, Expr)>,
        span: Span,
    ) -> (ExprKind, Type) {
        self.fits_in_tuple(values.len(), span);
        if values.is_empty() || self.missing_value(&values, "tuple") {
            return self.broken();
        }
        for item in &values {
            if item.ty.foreign().is_some() {
                self.can_keep(&item.ty, item.span);
            }
        }

        let ty = Type::Tuple(values.iter().map(|item| item.ty.clone()).collect());
        let body = Expr { kind: ExprKind::Tuple(values), ty, span };
        let held = self.with_tuple_slots(waiting, body);
        (held.kind, held.ty)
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
        let mut items = projections(value.clone(), parts);
        for (item, ty) in items.iter_mut().zip(types) {
            item.ty = ty.clone();
        }
        Expr { kind: ExprKind::Tuple(items), ty: wanted.clone(), span }
    }

    /// `of[at]`, where `of` is a tuple with these parts.
    pub fn part_at(&mut self, of: Expr, parts: &[Type], at: &tree::Expr) -> (ExprKind, Type) {
        let (digits, is_behind) = match &at.kind {
            tree::ExprKind::Int(digits) => (digits, false),
            tree::ExprKind::Unary(op, inner) if *op != tree::Unary::Invert => match &inner.kind {
                tree::ExprKind::Int(digits) => (digits, *op == tree::Unary::Negative),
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
            let message =
                format!("a tuple holds up to {MOST} values so far, and this would be {count}");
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
