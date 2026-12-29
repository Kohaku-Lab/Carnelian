//! Scanning conditions and blocks for `None`-checked places and how they are used.

use crate::lower::declarations::{asked_place, AskedPlace};
use crate::program::{self, ExprKind, Logic};
use crate::types::Type;

/// The distinct places that a condition asks for `None`, when none depends on an earlier one.
pub(super) fn are_there(condition: &program::Expr) -> Option<Vec<(AskedPlace, &program::Expr)>> {
    let ExprKind::Logic { op: Logic::And, left, right } = &condition.kind else {
        return is_there(condition).map(|place| vec![(place, condition)]);
    };
    if right.asks() {
        return None;
    }

    let all = [are_there(left)?, are_there(right)?].concat();
    let is_new = |at: usize| all[..at].iter().all(|(place, _)| *place != all[at].0);
    (0..all.len()).all(is_new).then_some(all)
}

/// The variable or field chain that a condition asks for `None`, when it holds for every other value.
fn is_there(condition: &program::Expr) -> Option<AskedPlace> {
    let of = match &condition.kind {
        ExprKind::IsNone { of, is_not: true } => of,
        ExprKind::Truth(of) if matches!(of.ty.bare(), Type::Class(..) | Type::Rust(_)) => of,
        _ => return None,
    };
    matches!(of.ty, Type::Maybe(_)).then(|| asked_place(of)).flatten()
}

/// How an `AskedPlace` and its ancestors are used in a block or expression.
#[derive(Default)]
pub(super) struct Found {
    pub known: bool,
    pub whole: bool,
    pub ancestor_whole: bool,
}

impl Found {
    /// Scans a slice of statements for uses of `place`.
    pub(super) fn in_lines(lines: &[program::Stmt], place: &AskedPlace) -> Self {
        let mut found = Self::default();
        found.lines(lines, place);
        found
    }

    /// Whether `place` is used only through `Known` and never as a whole `Option`.
    pub(super) fn is_value(&self) -> bool {
        self.known && !self.whole
    }

    /// Scans statements and their nested blocks.
    fn lines(&mut self, lines: &[program::Stmt], place: &AskedPlace) {
        for line in lines {
            line.values().into_iter().for_each(|value| self.value(value, place));
            line.blocks().into_iter().for_each(|block| self.lines(block, place));
        }
    }

    /// Scans one expression.
    pub(super) fn value(&mut self, value: &program::Expr, place: &AskedPlace) {
        if let ExprKind::Known(inner) = &value.kind {
            if asked_place(inner).as_ref() == Some(place) {
                self.known = true;
                return;
            }
        }
        if asked_place(value).as_ref() == Some(place) {
            self.whole = true;
            return;
        }

        if matches!(&value.kind, ExprKind::Field { of, .. } if is_strict_ancestor(of, place)) {
            return;
        }
        if is_strict_ancestor(value, place) {
            self.ancestor_whole = true;
            return;
        }
        value.children().into_iter().for_each(|child| self.value(child, place));
    }
}

/// Whether `expr` names a strict prefix of `place` (e.g. `self` for `self.head`).
fn is_strict_ancestor(expr: &program::Expr, place: &AskedPlace) -> bool {
    asked_place(expr).is_some_and(|p| {
        p.var == place.var
            && p.fields.len() < place.fields.len()
            && place.fields.starts_with(&p.fields)
    })
}
