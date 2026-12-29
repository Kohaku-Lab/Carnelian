//! Names and field chains that are not `None` at a line, because the program asked or set them.

use crate::check::checker::Checker;
use crate::check::flow::KnownPlace;
use crate::check::sharing::{Nodes, Step};
use crate::program::{self, ExprKind as Checked, Logic, VarId};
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
            ExprKind::IsNone { of, is_not } if *is_not == holds => self.has_value(of),
            ExprKind::Call { callee, args } if self.checks_type(callee) => {
                if let [value, _] = args.as_slice() {
                    if let Some(place) = self.written_place(&value.value) {
                        let facts = self.state.known.entry(place).or_default();
                        facts.present |= holds;

                        if let Some((members, target)) = self.union_tests.get(&condition.span.start)
                        {
                            let excluded = members.iter().filter(|ty| (*ty == target) != holds);
                            facts.excluded.extend(excluded.cloned());
                        }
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

    /// Invalidates narrowed fields affected by writing `of.field` (`target`), and records
    /// `target` as known when `has_value` is true (e.g. `self.head = Node(...)`).
    pub fn invalidate_field(
        &mut self,
        of: &program::Expr,
        field: &str,
        target: &program::Expr,
        has_value: bool,
    ) {
        let of_nodes = self.nodes(of);
        let target_place = canonical_place(target);

        let drop: Vec<KnownPlace> = self
            .state
            .known
            .keys()
            .filter(|kp| self.field_write_affects(kp, target_place.as_ref(), field, &of_nodes))
            .cloned()
            .collect();
        for one in drop {
            self.state.known.remove(&one);
        }

        if has_value {
            if let Some(tp) = target_place {
                self.state.known.entry(tp).or_default().present = true;
            }
        }
    }

    /// Invalidates narrowed fields beneath `place` or on any object overlapping `changed`.
    pub fn invalidate_under(&mut self, place: &program::Expr, changed: &Nodes) {
        let place_key = canonical_place(place);

        let drop: Vec<KnownPlace> = self
            .state
            .known
            .keys()
            .filter(|kp| self.mutation_affects(kp, place_key.as_ref(), changed))
            .cloned()
            .collect();
        for one in drop {
            self.state.known.remove(&one);
        }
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
    fn written_place(&self, expr: &Expr) -> Option<KnownPlace> {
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

    /// Whether writing `field` on an object in `of_nodes` (at `target`) may invalidate `kp`.
    fn field_write_affects(
        &self,
        kp: &KnownPlace,
        target: Option<&KnownPlace>,
        field: &str,
        of_nodes: &Nodes,
    ) -> bool {
        if let Some(tp) = target {
            if kp.var == tp.var && kp.fields.starts_with(&tp.fields) {
                return true;
            }
        }
        if of_nodes.is_empty() || kp.fields.is_empty() {
            return false;
        }

        let mut owner = self.state.heap.vars.get(kp.var).cloned().unwrap_or_default();
        for step in &kp.fields {
            if step == field && owner.iter().any(|node| of_nodes.contains(node)) {
                return true;
            }
            owner = self.state.heap.step(&owner, &Step::Field(step.clone()));
        }
        false
    }

    /// Whether an opaque/mutable call on `place_key` changing `changed` may invalidate `kp`.
    fn mutation_affects(
        &self,
        kp: &KnownPlace,
        place_key: Option<&KnownPlace>,
        changed: &Nodes,
    ) -> bool {
        if kp.fields.is_empty() {
            return false;
        }

        if let Some(pk) = place_key.filter(|pk| pk.var == kp.var) {
            if pk.fields.starts_with(&kp.fields) {
                return false;
            }
            if kp.fields.starts_with(&pk.fields) && kp.fields.len() > pk.fields.len() {
                return true;
            }
        }

        if changed.is_empty() {
            return false;
        }
        let mut owner = self.state.heap.vars.get(kp.var).cloned().unwrap_or_default();
        for step in &kp.fields {
            if owner.iter().any(|node| changed.contains(node)) {
                return true;
            }
            owner = self.state.heap.step(&owner, &Step::Field(step.clone()));
        }
        false
    }
}
