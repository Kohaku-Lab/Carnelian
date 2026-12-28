//! Lines that change something and look at it at once.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};

impl Checker {
    /// Checks that no part of a value looks at a place while another part of it changes that.
    pub fn settled(&mut self, value: &Expr) {
        let mut found = Vec::new();

        value.walk(&mut |one| {
            // The parts of these are done one after the other, or get copies.
            let is_in_order = matches!(
                one.kind,
                ExprKind::Choice { .. }
                    | ExprKind::Logic { .. }
                    | ExprKind::Hold { .. }
                    | ExprKind::Method { .. }
            );

            if !is_in_order {
                found.extend(conflict(&one.children()));
            }
        });

        if let Some(place) = found.first() {
            let message = "another part of this line changes this at the same time";
            let wrong = Diagnostic::new(Kind::Type, place.span, message);
            self.found.push(wrong.or("do one of them on a line before", "first = ..."));
        }
    }
}

/// One of these values that has a place in it, which another one changes.
fn conflict<'a>(parts: &[&'a Expr]) -> Option<&'a Expr> {
    parts.iter().enumerate().find_map(|(at, part)| {
        let place = seen(part);

        // Something new keeps what it was made of. Only a change after that is too late.
        let held = match place {
            Some(_) => vec![],
            None if part.ty.can_change() => part.places(),
            None => vec![],
        };
        let held: Vec<&Expr> = held.into_iter().filter(|one| one.ty.can_change()).collect();

        let mut others = parts.iter().enumerate().filter(|(other, _)| *other != at);
        let is_changed = others.any(|(other, value)| {
            place.is_some_and(|place| changes(value, place))
                || other > at && held.iter().any(|place| changes(value, place))
        });
        is_changed.then_some(*part)
    })
}

/// The place that a value is a reference to, if it is one.
fn seen(value: &Expr) -> Option<&Expr> {
    match &value.kind {
        ExprKind::Lend(place) => Some(place),
        ExprKind::Slice { of, .. } => seen(of),
        _ => (value.is_place() && !value.ty.is_plain()).then_some(value),
    }
}

/// Whether working out `value` changes `place`.
fn changes(value: &Expr, place: &Expr) -> bool {
    let mut found = false;
    value.walk(&mut |one| found |= one.changed().is_some_and(|changed| changed.overlaps(place)));
    found
}
