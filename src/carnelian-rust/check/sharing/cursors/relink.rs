//! Detection of in-place linked-list relinking loops (`while place is not None: ...`).

use crate::check::checker::Checker;
use crate::check::flow::{canonical_place, KnownPlace};
use crate::check::sharing::cursors::{is_mutable_root, is_steady_non_any, mentions_var};
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::types::Type;

/// Site-keyed plan for an in-place linked-list relinking loop discovered across check passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkSpec {
    pub loop_span: Span,
    pub take_site: Option<usize>,
    pub field: String,
    pub rest_site: usize,
    pub acc_site: usize,
}

impl Checker {
    /// Finds in-place linked-list relinking loops that can be lowered safely via `.take()`.
    pub fn find_relinks(&mut self, lines: &[Stmt]) {
        self.scan_relink_block(lines);
    }

    /// Scans one block (and nested blocks) for in-place relinking loops.
    fn scan_relink_block(&mut self, block: &[Stmt]) {
        for (idx, line) in block.iter().enumerate() {
            for sub in line.blocks() {
                self.scan_relink_block(sub);
            }

            let StmtKind::While { condition, body } = &line.kind else { continue };
            if self.relinks.iter().any(|r| r.loop_span == line.span) {
                continue;
            }
            if let Some(spec) = self.match_relink_loop(block, idx, condition, body, line.span) {
                self.relinks.push(spec);
                self.again = true;
            }
        }
    }

    /// Checks whether `block[idx]` is a safe 4-step in-place linked-list relinking loop.
    fn match_relink_loop(
        &self,
        block: &[Stmt],
        idx: usize,
        condition: &Expr,
        body: &[Stmt],
        loop_span: Span,
    ) -> Option<RelinkSpec> {
        let place = while_some_place(condition)?;
        let Type::Class(class, _) = place.ty.bare() else { return None };
        if !matches!(place.ty, Type::Maybe(_)) || !is_steady_non_any(place) {
            return None;
        }

        let place_key = canonical_place(place)?;
        if !is_mutable_root(self.vars[place_key.var].role) || body.len() < 4 {
            return None;
        }

        let (prefix, tail) = body.split_at(body.len() - 4);
        let (field, rest, acc) = self.match_relink_tail(class, &place.ty, &place_key, tail)?;
        if !acc_starts_none(&block[..idx], acc) || !prefix_is_safe(prefix, &place_key, acc) {
            return None;
        }

        let take_site = match place_key.fields.is_empty() {
            true => self.check_take_init(block, idx, place_key.var, body)?,
            false => None,
        };

        Some(RelinkSpec {
            loop_span,
            take_site,
            field,
            rest_site: self.vars[rest].site,
            acc_site: self.vars[acc].site,
        })
    }

    /// Matches the canonical 4-step rotation at the end of a relinking loop body.
    fn match_relink_tail(
        &self,
        class: &str,
        place_ty: &Type,
        place_key: &KnownPlace,
        tail: &[Stmt],
    ) -> Option<(String, VarId, VarId)> {
        let [s1, s2, s3, s4] = tail else { return None };

        let StmtKind::Set { var: rest, value: v1, is_first: true } = &s1.kind else { return None };
        let ExprKind::Field { of: of1, name: field } = &v1.kind else { return None };
        if canonical_place(of1).as_ref() != Some(place_key)
            || !self.is_self_boxed_field(class, field)
        {
            return None;
        }

        let StmtKind::Put { place: p2, value: v2 } = &s2.kind else { return None };
        let ExprKind::Field { of: of2, name: field2 } = &p2.kind else { return None };
        let ExprKind::Local(acc) = v2.kind else { return None };
        if canonical_place(of2).as_ref() != Some(place_key)
            || field2 != field
            || acc == *rest
            || self.vars[acc].role != Role::Local
            || self.vars[acc].ty != *place_ty
        {
            return None;
        }

        let StmtKind::Set { var: acc2, value: v3, is_first: false } = &s3.kind else {
            return None;
        };
        let of3 = match &v3.kind {
            ExprKind::Some(inner) => inner,
            _ => v3,
        };
        if *acc2 != acc || canonical_place(of3).as_ref() != Some(place_key) {
            return None;
        }

        let step4_ok = match (&s4.kind, place_key.fields.is_empty()) {
            (StmtKind::Set { var, value, is_first: false }, true) => {
                *var == place_key.var && matches!(value.kind, ExprKind::Local(r) if r == *rest)
            }
            (StmtKind::Put { place, value }, false) => {
                canonical_place(place).as_ref() == Some(place_key)
                    && matches!(value.kind, ExprKind::Local(r) if r == *rest)
            }
            _ => false,
        };
        step4_ok.then(|| (field.clone(), *rest, acc))
    }

    /// Verifies Form A (`at = self.head`) or a fresh owned local before the relinking loop.
    fn check_take_init(
        &self,
        block: &[Stmt],
        loop_idx: usize,
        at: VarId,
        body: &[Stmt],
    ) -> Option<Option<usize>> {
        let init_idx = block[..loop_idx].iter().rposition(
            |s| matches!(s.kind, StmtKind::Set { var, is_first: true, .. } if var == at),
        )?;
        let StmtKind::Set { value: init, .. } = &block[init_idx].kind else { return None };

        if !matches!(init.kind, ExprKind::Field { .. }) {
            return Some(None);
        }
        if !is_steady_non_any(init) {
            return None;
        }

        let src_key = canonical_place(init)?;
        let src_owner = src_key.var;
        if src_owner == at || !is_mutable_root(self.vars[src_owner].role) {
            return None;
        }
        if block[init_idx + 1..loop_idx]
            .iter()
            .any(|s| mentions_var(s, src_owner) || assigns_var(s, at))
            || body.iter().any(|s| mentions_var(s, src_owner))
        {
            return None;
        }

        // The source field must be overwritten before anything reads `src_owner` again.
        let first_after = block[loop_idx + 1..].iter().find(|s| mentions_var(s, src_owner))?;
        let StmtKind::Put { place, value } = &first_after.kind else { return None };
        let restored =
            canonical_place(place).as_ref() == Some(&src_key) && !value.vars().contains(&src_owner);
        restored.then_some(Some(self.vars[at].site))
    }

    /// Whether `class.field` is a self-referential boxed field (`Option<Box<Self>>`).
    fn is_self_boxed_field(&self, class: &str, field: &str) -> bool {
        let Some(head) = self.heads.get(class) else { return false };
        head.params.iter().any(|p| p.name == field && p.boxed && p.ty.bare().key() == Some(class))
    }
}

/// Extracts `place` from `while place is not None:` or `while place:`.
pub(super) fn while_some_place(condition: &Expr) -> Option<&Expr> {
    match &condition.kind {
        ExprKind::IsNone { of, is_not: true } | ExprKind::Truth(of) => Some(of),
        _ => None,
    }
}

/// Whether `acc` is initialized to `None` before the loop and untouched until the loop starts.
fn acc_starts_none(before: &[Stmt], acc: VarId) -> bool {
    let Some(idx) = before
        .iter()
        .rposition(|s| matches!(s.kind, StmtKind::Set { var, is_first: true, .. } if var == acc))
    else {
        return false;
    };
    let is_none = matches!(
        &before[idx].kind,
        StmtKind::Set { value, .. } if matches!(value.kind, ExprKind::Nothing)
    );
    is_none && !before[idx + 1..].iter().any(|s| mentions_var(s, acc))
}

/// Whether `stmt` reassigns `var`.
fn assigns_var(stmt: &Stmt, var: VarId) -> bool {
    matches!(stmt.kind, StmtKind::Set { var: v, .. } if v == var)
        || stmt.blocks().into_iter().flatten().any(|sub| assigns_var(sub, var))
}

/// Whether `prefix` before the 4 relink statements has no early exits and never observes `place`
/// or `acc` outside the narrowed `Known(place)` node.
fn prefix_is_safe(prefix: &[Stmt], place_key: &KnownPlace, acc: VarId) -> bool {
    prefix.iter().all(|stmt| {
        if is_unsafe_prefix_stmt(stmt, place_key.var, acc) {
            return false;
        }
        let values_ok = stmt.values().into_iter().all(|v| expr_prefix_ok(v, place_key));
        values_ok && stmt.blocks().into_iter().all(|sub| prefix_is_safe(sub, place_key, acc))
    })
}

/// Whether a single statement kind cannot appear in a relinking loop prefix.
fn is_unsafe_prefix_stmt(stmt: &Stmt, place_var: VarId, acc: VarId) -> bool {
    matches!(
        stmt.kind,
        StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Return(_)
            | StmtKind::Raise { .. }
            | StmtKind::Again { .. }
            | StmtKind::Try(_)
    ) || assigns_var(stmt, place_var)
        || mentions_var(stmt, acc)
}

/// Checks that `expr` never leaves early and only mentions `place_key.var` via `Known(place_key)`.
fn expr_prefix_ok(expr: &Expr, place_key: &KnownPlace) -> bool {
    match &expr.kind {
        ExprKind::Handled { .. } | ExprKind::Leave(..) => false,
        ExprKind::Known(inner) if canonical_place(inner).as_ref() == Some(place_key) => true,
        ExprKind::Local(v) if *v == place_key.var => false,
        _ => expr.children().into_iter().all(|child| expr_prefix_ok(child, place_key)),
    }
}
