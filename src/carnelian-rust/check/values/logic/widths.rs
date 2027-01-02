//! Numeric literals in comparisons take their precision from their immediate neighbors.

use crate::check::checker::Checker;
use crate::check::values::atoms::parts;
use crate::check::values::calls::{says_no_type, widened};
use crate::check::values::{fitted, stored_type};
use crate::program::{Comparison, Expr, ExprKind};
use crate::syntax::tree::{Expr as Input, ExprKind as Kind, Unary};
use crate::types::{Size, Type};

/// Only a literal and its sign have no precision of their own.
fn digits(input: &Input) -> &Kind {
    match &input.kind {
        Kind::Unary(Unary::Negative | Unary::Positive, inner) => &inner.kind,
        other => other,
    }
}

/// A number can wait for the next checked operand without moving an evaluation.
pub(super) fn number(input: &Input) -> bool {
    matches!(digits(input), Kind::Int(_) | Kind::Float(_))
}

/// Signed digits wide enough to recognize the upper endpoint of u64.
fn integer(input: &Input) -> Option<i128> {
    let Kind::Int(text) = digits(input) else { return None };
    let (word, radix) = parts(text);
    let n = i128::from_str_radix(&word, radix).ok()?;
    Some(if matches!(input.kind, Kind::Unary(Unary::Negative, _)) { -n } else { n })
}

/// A limit remains a comparison operand so that evaluating the other side is never skipped.
fn limit(raw: &Input, ty: &Type) -> Option<Expr> {
    let size = match ty {
        Type::Int => Size::I64,
        Type::Sized(size) if !size.is_float() => *size,
        _ => return None,
    };
    let end = size.limit(integer(raw)?)?;
    Some(widened(Expr { kind: ExprKind::Limit(end), ty: ty.clone(), span: raw.span }))
}

/// The common type of values compared with a member, not the type of the container.
fn member(of: &Type) -> Option<&Type> {
    match of {
        Type::List(ty) | Type::Set(ty) | Type::Dict(ty, _) => Some(ty),
        Type::Tuple(items) => items.first().filter(|t| items.iter().all(|one| one == *t)),
        _ => None,
    }
}

/// A literal in the middle of a chain must work at both comparisons without being evaluated twice.
fn context(at: usize, values: &[Option<Expr>], rest: &[(Comparison, Input)]) -> Option<Type> {
    let before = at.checked_sub(1).and_then(|index| {
        let value = values[index].as_ref()?;
        match rest[index].0 {
            Comparison::In | Comparison::NotIn | Comparison::Is | Comparison::IsNot => None,
            _ => Some(stored_type(value)),
        }
    });

    let after = values.get(at + 1).and_then(|item| {
        let value = item.as_ref()?;
        match rest[at].0 {
            Comparison::Is | Comparison::IsNot => None,
            Comparison::In | Comparison::NotIn => member(&value.ty),
            _ => Some(stored_type(value)),
        }
    });

    match (at, rest.len()) {
        (0, _) => after,
        (index, len) if index == len => before,
        _ if before == after => before,
        _ => None,
    }
    .cloned()
}

impl Checker {
    /// Resolve only deferred digits. Previously checked calls and variables stay in source order.
    pub(super) fn comparison_numbers(
        &mut self,
        first: &Input,
        rest: &[(Comparison, Input)],
        values: &mut [Option<Expr>],
    ) {
        for at in 0..values.len() {
            if values[at].is_some() {
                continue;
            }
            let raw = if at == 0 { first } else { &rest[at - 1].1 };
            let width = context(at, values, rest);
            let membership = matches!(rest.get(at), Some((Comparison::In | Comparison::NotIn, _)));
            let checked = width.and_then(|ty| {
                let bound = if membership { None } else { limit(raw, &ty) };
                bound.or_else(|| self.number_beside(raw, &ty))
            });
            values[at] = Some(checked.unwrap_or_else(|| self.value(raw)));
        }
    }

    /// The same literal means the same number in a comparison and in a pattern.
    pub(in crate::check) fn number_beside(&mut self, raw: &Input, ty: &Type) -> Option<Expr> {
        match (digits(raw), ty.widened()) {
            (Kind::Float(_), Type::Float) => {
                let value = self.value_as(raw, Some(ty));
                Some(widened(fitted(value, ty)))
            }
            (Kind::Int(_), Type::BigInt | Type::Int) => {
                // Fixed integers use the existing comparison range check, not an assignment.
                Some(widened(self.value_as(raw, Some(ty))))
            }
            _ => None,
        }
    }

    /// Compare with an already checked operand. A new dict can take only the key width from it.
    pub(super) fn comparison_operand(
        &mut self,
        before: Option<&Expr>,
        op: Comparison,
        right: &Input,
    ) -> Expr {
        let Some(before) = before else { return self.value(right) };
        if let Kind::Dict(entries) = &right.kind {
            if matches!(op, Comparison::In | Comparison::NotIn) && !entries.is_empty() {
                let keys = entries.iter().map(|(key, _)| key);
                if let Some(width) = shared_width(keys, stored_type(before)) {
                    let source = std::mem::take(&mut self.is_source);
                    let made = self.dictionary(entries, Some(&width), None, right.span);
                    return self.checked_value(right, made, None, source);
                }
            }
        }

        let wanted = container(before, op, right);
        self.value_as(right, wanted.as_ref())
    }
}

/// The element type must hold every literal. Never truncate an outlying member.
fn shared_width<'a>(items: impl Iterator<Item = &'a Input>, ty: &Type) -> Option<Type> {
    let mut width = ty;
    for input in items {
        match (digits(input), ty.widened()) {
            (Kind::Int(_), Type::BigInt) => {}

            (Kind::Int(_), Type::Int) => {
                let n = i64::try_from(integer(input)?).ok()?;
                if matches!(ty, Type::Sized(size) if !size.holds(n)) {
                    width = &Type::Int;
                }
            }

            (Kind::Float(text), Type::Float) => {
                let n = text.parse::<f64>().ok()?;
                if matches!(ty, Type::Sized(size) if !size.holds_float(n)) {
                    width = &Type::Float;
                }
            }
            _ => return None,
        }
    }
    Some(width.clone())
}

/// All-literal collections at a membership test can use the width of the needle.
fn container(before: &Expr, op: Comparison, right: &Input) -> Option<Type> {
    let is_many = matches!(before.ty, Type::List(_) | Type::Set(_) | Type::Dict(..));
    let union_list = matches!(op, Comparison::Equal | Comparison::Differs)
        && matches!(&before.ty, Type::List(item) if item.bare().union().is_some());
    if union_list || is_many && says_no_type(right) {
        return Some(before.ty.clone());
    }
    if !matches!(op, Comparison::In | Comparison::NotIn) {
        return None;
    }

    let width = stored_type(before);
    let (Kind::List(items) | Kind::Tuple(items) | Kind::Set(items)) = &right.kind else {
        return None;
    };
    if items.is_empty() {
        return None;
    }
    let item = Box::new(shared_width(items.iter(), width)?);
    Some(if matches!(right.kind, Kind::Set(_)) { Type::Set(item) } else { Type::List(item) })
}
