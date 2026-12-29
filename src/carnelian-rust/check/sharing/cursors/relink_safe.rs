//! Safety predicates for in-place linked-list relinking loops.

use crate::check::checker::Checker;
use crate::check::flow::{canonical_place, KnownPlace};
use crate::check::sharing::cursors::{is_mutable_root, is_steady_non_any, mentions_var};
use crate::program::{Expr, ExprKind, Stmt, StmtKind, VarId};

impl Checker {
    /// Verifies Form A (`at = self.head`) or a fresh owned local before the relinking loop.
    pub(super) fn check_take_init(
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
}

/// Extracts `place` from `while place is not None:` or `while place:`.
pub(super) fn while_some_place(condition: &Expr) -> Option<&Expr> {
    match &condition.kind {
        ExprKind::IsNone { of, is_not: true } | ExprKind::Truth(of) => Some(of),
        _ => None,
    }
}

/// Matches step 4 (`place = rest`) for either a local or a field place.
pub(super) fn match_step4(place_key: &KnownPlace, rest: VarId, s4: &Stmt) -> bool {
    match (&s4.kind, place_key.fields.is_empty()) {
        (StmtKind::Set { var, value, is_first: false }, true) => {
            *var == place_key.var && matches!(value.kind, ExprKind::Local(r) if r == rest)
        }
        (StmtKind::Put { place, value }, false) => {
            canonical_place(place).as_ref() == Some(place_key)
                && matches!(value.kind, ExprKind::Local(r) if r == rest)
        }
        _ => false,
    }
}

/// Whether `acc` is initialized to `None` before the loop and untouched until the loop starts.
pub(super) fn acc_starts_none(before: &[Stmt], acc: VarId) -> bool {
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
pub(super) fn assigns_var(stmt: &Stmt, var: VarId) -> bool {
    matches!(stmt.kind, StmtKind::Set { var: v, .. } if v == var)
        || stmt.blocks().into_iter().flatten().any(|sub| assigns_var(sub, var))
}

/// Whether `prefix` before step 1 has no early exits and never observes `place` or `accs`
/// outside the narrowed `Known(place)` node.
pub(super) fn prefix_is_safe(prefix: &[Stmt], place_key: &KnownPlace, accs: &[VarId]) -> bool {
    prefix.iter().all(|stmt| {
        if is_unsafe_prefix_stmt(stmt, place_key.var, accs) {
            return false;
        }
        let values_ok = stmt.values().into_iter().all(|v| expr_prefix_ok(v, place_key));
        values_ok && stmt.blocks().into_iter().all(|sub| prefix_is_safe(sub, place_key, accs))
    })
}

/// Whether `lines` after `rest = place.<field>` have no early exits, do not mutate `rest`, and
/// never observe `place.<field>` or bare `place` (since `<field>` was already moved into `rest`).
pub(super) fn after_take_safe(
    lines: &[Stmt],
    place_key: &KnownPlace,
    field: &str,
    rest: VarId,
    accs: &[VarId],
) -> bool {
    lines.iter().all(|stmt| {
        if is_unsafe_prefix_stmt(stmt, place_key.var, accs) || assigns_var(stmt, rest) {
            return false;
        }
        let mutates_rest = matches!(
            &stmt.kind,
            StmtKind::Put { place, .. } | StmtKind::Delete(place) if place.root() == Some(rest)
        ) || stmt.values().into_iter().any(|v| v.changed_vars().contains(&rest));
        if mutates_rest {
            return false;
        }

        let values_ok = stmt.values().into_iter().all(|v| expr_after_take_ok(v, place_key, field));
        values_ok
            && stmt
                .blocks()
                .into_iter()
                .all(|sub| after_take_safe(sub, place_key, field, rest, accs))
    })
}

/// Whether a single statement kind cannot appear in a relinking loop prefix or branch body.
fn is_unsafe_prefix_stmt(stmt: &Stmt, place_var: VarId, accs: &[VarId]) -> bool {
    matches!(
        stmt.kind,
        StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Return(_)
            | StmtKind::Raise { .. }
            | StmtKind::Again { .. }
            | StmtKind::Try(_)
    ) || assigns_var(stmt, place_var)
        || accs.iter().any(|acc| mentions_var(stmt, *acc))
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

/// Checks that `expr` after `rest = place.<field>` only accesses non-`<field>` fields of `place`.
pub(super) fn expr_after_take_ok(expr: &Expr, place_key: &KnownPlace, field: &str) -> bool {
    match &expr.kind {
        ExprKind::Handled { .. } | ExprKind::Leave(..) => false,
        ExprKind::Field { of, name }
            if matches!(
                &of.kind,
                ExprKind::Known(inner) if canonical_place(inner).as_ref() == Some(place_key)
            ) =>
        {
            name != field
        }
        ExprKind::Local(v) if *v == place_key.var => false,
        _ => expr.children().into_iter().all(|child| expr_after_take_ok(child, place_key, field)),
    }
}
