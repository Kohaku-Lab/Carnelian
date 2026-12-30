//! Lines that change something and look at it at once.

use crate::check::checker::Checker;
use crate::contracts;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};

impl Checker {
    /// Checks that no part of a value looks at a place while another part of it changes that.
    pub fn settled(&mut self, value: &Expr) {
        if self.by_steps {
            return;
        }
        let mut found = Vec::new();

        value.walk(&mut |one| {
            // The parts of these are done one after the other, or get copies.
            let is_in_order = matches!(
                one.kind,
                ExprKind::Choice { .. } | ExprKind::Logic { .. } | ExprKind::Hold { .. }
            );

            match &one.kind {
                ExprKind::Method { of, args, .. } | ExprKind::CallMethod { of, args, .. }
                    if one.changed().is_some()
                        && args.iter().any(|arg| conflicts_with_entry(of, arg)) =>
                {
                    found.push(&**of);
                }

                // What a method changes is found last, and has to be the same as before.
                ExprKind::Method { method, of, args } if contracts::changes(*method, &of.ty) => {
                    found.extend(args.iter().any(|arg| moves(arg, of)).then_some(&**of));
                }
                _ if !is_in_order => found.extend(conflict(&one.children())),
                _ => {}
            }
        });

        if let Some(place) = found.first() {
            self.not_settled(place);
        }
    }

    /// Checks that `value` does not lead `target`, to which it is added, to something else.
    pub fn stays_there(&mut self, target: &Expr, value: &Expr) {
        if self.by_steps {
            return;
        }
        let (of, at) = match &target.kind {
            ExprKind::Field { of, .. } => (of, None),
            ExprKind::Index { of, at: key } | ExprKind::Entry { of, key } => (of, Some(key)),
            _ => return,
        };

        let keys = at.into_iter().flat_map(|key| key.places());
        let is_changed = keys.into_iter().any(|key| changes(value, key));
        if is_changed || moves(value, of) || conflicts_with_entry(of, value) {
            self.not_settled(target);
        }
    }

    /// Says that one part of a line changes what another one looks at.
    pub fn not_settled(&mut self, place: &Expr) {
        let message = "another part of this line changes this at the same time";
        let wrong = Diagnostic::new(Kind::Type, place.span, message);
        self.found.push(wrong.or("do one of them on a line before", "first = ..."));
    }
}

/// An argument cannot run ahead of an insertion or read the dict while its entry is borrowed.
fn conflicts_with_entry(place: &Expr, arg: &Expr) -> bool {
    let mut current = place;
    while let Some(parent) = current.part_of() {
        if current.inserts_entry() {
            return arg.does_something() || parent.root().is_some_and(|v| arg.vars().contains(&v));
        }
        current = parent;
    }
    false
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

/// Whether working out `value` may lead `place` to something else: it changes what the place is in, or
/// a number or key on the way.
fn moves(value: &Expr, place: &Expr) -> bool {
    let on_the_way = place.places();

    value.changed_places().into_iter().any(|changed| {
        let is_around = changed.holds(place) && !place.holds(changed);
        is_around || on_the_way.iter().skip(1).any(|one| changed.overlaps(one))
    })
}

/// Whether working out `value` changes `place`.
fn changes(value: &Expr, place: &Expr) -> bool {
    let mut found = false;
    value.walk(&mut |one| found |= one.changed().is_some_and(|changed| changed.overlaps(place)));
    found
}
