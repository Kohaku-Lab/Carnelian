//! Names and field chains that are not `None` at a line, because the program asked or set them.

use crate::check::checker::Checker;
use crate::check::flow::KnownPlace;
use crate::program::{self, Comparison, ExprKind as Checked, Logic, VarId};
use crate::syntax::tree::{Expr, ExprKind};
use crate::types::Type;

/// Extracts the root variable and field chain of a checked expression, ignoring `Known` wrappers.
pub fn canonical_place(expr: &program::Expr) -> Option<KnownPlace> {
    match &expr.kind {
        Checked::Local(var) => Some(KnownPlace { var: *var, fields: Vec::new() }),
        Checked::Field { of, name } => {
            let mut place = canonical_place(of)?;
            place.fields.push(name.clone());
            Some(place)
        }
        Checked::Known(inner) => canonical_place(inner),
        _ => None,
    }
}

impl Checker {
    /// Notes what is known where `condition` holds, or where it does not.
    pub fn assume(&mut self, condition: &Expr, holds: bool) {
        match &condition.kind {
            ExprKind::Compare { first, rest } if holds || rest.len() == 1 => {
                self.presence(first, rest, holds);
            }

            ExprKind::Call { callee, args } if self.checks_type(callee) => {
                if let [value, _] = args.as_slice() {
                    if let Some(place) = self.written_place(&value.value) {
                        self.tested_types(place, condition.span.start, holds);
                    }
                }
            }

            ExprKind::Name(_) | ExprKind::Attribute { .. } if holds => self.has_value(condition),
            ExprKind::Not(inner) => self.assume(inner, !holds),

            // Both sides are as they are only here: `a and b` holds, or `a or b` does not.
            ExprKind::Logic { op, left, right } if (*op == Logic::And) == holds => {
                self.assume(left, holds);
                if let Some(lost) = self.invalidated.get(&left.span.end) {
                    for place in lost {
                        self.state.known.remove(place);
                    }
                }
                self.assume(right, holds);
            }
            _ => {}
        }
    }

    /// The alternatives still possible after a type question about a stable place.
    fn tested_types(&mut self, place: KnownPlace, at: usize, holds: bool) {
        let mut facts = self.state.known.remove(&place).unwrap_or_default();
        facts.present |= holds;
        let single = self.kinds.tests.get(&at);
        let targets = match self.union_tests.get(&at) {
            Some((members, targets)) => {
                let excluded = members.iter().filter(|ty| targets.contains(ty) != holds);
                facts.excluded.extend(excluded.cloned());
                targets.as_slice()
            }
            None => single.map_or(&[][..], std::slice::from_ref),
        };

        if !facts.possible.is_empty() {
            let mut next = Vec::new();
            for ty in &facts.possible {
                let covered = targets.iter().any(|target| self.test_covers(target, ty));
                if covered == holds {
                    next.push(ty.clone());
                } else if holds {
                    let below = targets.iter().filter(|target| self.test_covers(ty, target));
                    next.extend(below.cloned());
                }
            }

            facts.possible = next;
        } else if holds && targets.len() > 1 {
            facts.possible = targets.to_vec();
        }

        if holds {
            if let Some(target) = single {
                facts.kind = Some(target.clone());
            }
        }
        self.state.known.insert(place, facts);
    }

    /// Whether every value with this type passes the requested test.
    fn test_covers(&self, target: &Type, ty: &Type) -> bool {
        if target == ty {
            return true;
        }
        if let (Some(base), Some(name)) = (self.exception_name(target), self.exception_name(ty)) {
            return self.covers(&base, &name);
        }
        matches!((ty, target), (Type::Class(one, _), Type::Class(base, _)) if self.is_kind_of(one, base))
    }

    /// A successful chain proves every step; a failed chain does not say which step failed.
    fn presence(&mut self, first: &Expr, rest: &[(Comparison, Expr)], holds: bool) {
        let mut left = first;
        for (op, right) in rest {
            if matches!(op, Comparison::Is | Comparison::IsNot)
                && (*op == Comparison::IsNot) == holds
            {
                match (&left.kind, &right.kind) {
                    (ExprKind::None, _) => self.has_value(right),
                    (_, ExprKind::None) => self.has_value(left),
                    _ => {}
                }
            }

            left = right;
        }
    }

    /// Reads something that is only worked out where `condition` holds, or where it does not.
    pub fn supposing<T>(
        &mut self,
        condition: &Expr,
        holds: bool,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let mut before = self.state.known.clone();
        self.assume(condition, holds);
        let tested: Vec<_> = self.state.known.keys().cloned().collect();

        let made = inside(self);
        let lost: Vec<_> =
            tested.into_iter().filter(|p| !self.state.known.contains_key(p)).collect();
        if !lost.is_empty() {
            before.retain(|place, _| !lost.contains(place));
            self.invalidated.insert(condition.span.end, lost);
        }
        self.state.known = before;
        made
    }

    /// Reads a place as the single type left by the tests leading here.
    pub fn narrowed(&self, mut expr: program::Expr) -> program::Expr {
        let facts = canonical_place(&expr).and_then(|place| self.state.known.get(&place));
        let Some(facts) = facts else { return expr };
        if facts.present {
            if let Type::Maybe(ty) = &expr.ty {
                let (ty, span) = ((**ty).clone(), expr.span);
                expr = program::Expr { kind: Checked::Known(Box::new(expr)), ty, span };
            }
        }

        let known = facts.kind.as_ref().or(match facts.possible.as_slice() {
            [only] => Some(only),
            _ => None,
        });
        if let Some(ty) = self.narrowed_error(&expr.ty, known, &facts.excluded) {
            let span = expr.span;
            return program::Expr { kind: Checked::Known(Box::new(expr)), ty, span };
        }

        if let (Some(Type::Class(kind, _)), Type::Class(of, _)) = (known, &expr.ty) {
            if !self.is_kind_of(of, kind) {
                let (ty, span) = (self.own_type(kind), expr.span);
                return program::Expr { kind: Checked::Known(Box::new(expr)), ty, span };
            }
        }

        let Some(one) = expr.ty.union() else { return expr };
        let mut left = one.members.iter().filter(|ty| !facts.excluded.contains(*ty));
        let (Some(ty), None) = (left.next(), left.next()) else { return expr };
        let (ty, span) = (ty.clone(), expr.span);
        program::Expr { kind: Checked::Known(Box::new(expr)), ty, span }
    }

    /// The only member possible after matching a variant or storing it.
    pub fn selected(&mut self, subject: &program::Expr, tag: &str) {
        let Some(union) = subject.ty.bare().union() else { return };
        let Some(place) = canonical_place(subject) else { return };
        let facts = self.state.known.entry(place).or_default();
        facts.present = true;
        facts.excluded = union.members.iter().filter(|ty| ty.tag() != tag).cloned().collect();
    }

    /// Notes whether the new value of a name is not `None`, invalidating any fields beneath it.
    pub fn gets(&mut self, name: &str, has_value: bool) {
        let Some(place) = self.names.get(name).and_then(|one| canonical_place(&one.place)) else {
            return;
        };

        self.state
            .known
            .retain(|one, _| !(one.var == place.var && one.fields.starts_with(&place.fields)));
        if has_value {
            self.state.known.entry(place).or_default().present = true;
        }
    }

    /// Forgets everything known about `var` and any field chains rooted at `var`.
    pub fn invalidate_var(&mut self, var: VarId) {
        self.state.known.retain(|one, _| one.var != var);
    }

    /// Forgets what is known about the field `target` and what is below it, which gets another value. Then it
    /// `has_value`, or may be `None`.
    pub fn invalidate_field(&mut self, target: &program::Expr, has_value: bool) {
        let Some(target) = canonical_place(target) else { return };
        self.state.known.retain(|one, _| !one.is_in(&target));

        if has_value {
            self.state.known.entry(target).or_default().present = true;
        }
    }

    /// Forgets what is known about the fields of `place`.
    pub fn invalidate_under(&mut self, place: &program::Expr) {
        let Some(place) = canonical_place(place) else { return };
        let is_below =
            |one: &KnownPlace| one.is_in(&place) && one.fields.len() > place.fields.len();
        self.state.known.retain(|one, _| !is_below(one));
    }

    /// Forgets all narrowed fields (for example across an inline `rust:` block).
    pub fn invalidate_all_fields(&mut self) {
        self.state.known.retain(|one, facts| one.fields.is_empty() && facts.excluded.is_empty());
    }

    /// Notes that a written name or field chain is not `None`.
    pub fn has_value(&mut self, value: &Expr) {
        if let Some(place) = self.written_place(value) {
            self.state.known.entry(place).or_default().present = true;
        }
    }

    /// Resolves a written name or field chain to its canonical `KnownPlace`.
    pub(crate) fn written_place(&self, expr: &Expr) -> Option<KnownPlace> {
        match &expr.kind {
            ExprKind::Name(name) => canonical_place(&self.meaning(name)?.place),
            ExprKind::Attribute { of, name } => {
                let mut place = self.written_place(of)?;
                place.fields.push(name.text.clone());
                Some(place)
            }
            _ => None,
        }
    }
}
