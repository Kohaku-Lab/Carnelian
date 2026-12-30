//! In-place mutable cursors (`&mut T` reborrowing) and linked-list relinking loops.

mod relink;
mod relink_check;
mod relink_safe;

pub use relink::{RelinkSpec, RelinkStepSpec};

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, Mode, Role, Stmt, StmtKind, VarId};
use crate::types::Type;

impl Checker {
    /// Finds local cursors that can safely reborrow `&mut T` across a loop without cloning.
    pub fn find_cursors(&mut self, lines: &[Stmt]) {
        if self.by_steps {
            return;
        }
        self.scan_cursor_block(lines);
    }

    /// Scans one block (and nested blocks) for mutable cursor candidates.
    fn scan_cursor_block(&mut self, block: &[Stmt]) {
        for (start, line) in block.iter().enumerate() {
            for sub in line.blocks() {
                self.scan_cursor_block(sub);
            }

            let StmtKind::Set { var, value, is_first: true } = &line.kind else { continue };
            if self.is_cursor_candidate(*var, value, &block[start + 1..]) {
                self.cursors.insert(self.vars[*var].site);
                self.again = true;
            }
        }
    }

    /// Whether `var = init` is a safe mutable cursor over `rest` of its declaring block.
    fn is_cursor_candidate(&self, var: VarId, init: &Expr, rest: &[Stmt]) -> bool {
        let info = &self.vars[var];
        if self.cursors.contains(&info.site)
            || info.role != Role::Local
            || !matches!(info.ty, Type::Class(..))
            || !is_steady_non_any(init)
        {
            return false;
        }

        let Some(root) = init.root().filter(|r| *r != var) else { return false };
        if !is_mutable_root(self.vars[root].role) || self.cursors.contains(&self.vars[root].site) {
            return false;
        }

        let Some(end) = rest.iter().rposition(|stmt| mentions_var(stmt, var)) else {
            return false;
        };
        if root_touched_while_live(rest, var, root) {
            return false;
        }

        let mut state = CursorScan::default();
        scan_cursor_uses(&rest[..=end], var, false, &mut state) && state.has_step && state.has_mut
    }
}

/// Whether `root` is mentioned anywhere up through the last use of `var` in `block`.
fn root_touched_while_live(block: &[Stmt], var: VarId, root: VarId) -> bool {
    let Some(end) = block.iter().rposition(|stmt| mentions_var(stmt, var)) else {
        return false;
    };
    if block[..end].iter().any(|stmt| mentions_var(stmt, root)) {
        return true;
    }

    match &block[end].kind {
        StmtKind::If { condition, body, otherwise } => {
            condition.vars().contains(&root)
                || root_touched_while_live(body, var, root)
                || root_touched_while_live(otherwise, var, root)
        }
        _ => mentions_var(&block[end], root),
    }
}

/// Facts gathered while scanning a candidate cursor's live range.
#[derive(Default)]
struct CursorScan {
    has_step: bool,
    has_mut: bool,
}

/// Scans `lines` verifying that every reassignment of `var` steps strictly into a field of `var`
/// and that `var` never escapes as an owned value or closure capture.
fn scan_cursor_uses(lines: &[Stmt], var: VarId, in_try: bool, state: &mut CursorScan) -> bool {
    for line in lines {
        if escapes_stmt(line, var) || !record_cursor_stmt(line, var, in_try, state) {
            return false;
        }

        for value in line.values() {
            if value.changed_vars().contains(&var) {
                state.has_mut = true;
            }
        }

        let next_try = in_try || matches!(line.kind, StmtKind::Try(_));
        if !line.blocks().into_iter().all(|sub| scan_cursor_uses(sub, var, next_try, state)) {
            return false;
        }
    }
    true
}

/// Checks one statement's reassignment or direct mutation of cursor `var`.
fn record_cursor_stmt(line: &Stmt, var: VarId, in_try: bool, state: &mut CursorScan) -> bool {
    match &line.kind {
        StmtKind::Set { var: target, value, is_first: false } if *target == var => {
            if in_try || !is_strict_field_of(value, var) {
                return false;
            }
            state.has_step = true;
        }

        StmtKind::Put { place, .. } | StmtKind::Delete(place) if place.root() == Some(var) => {
            state.has_mut = true;
        }
        StmtKind::Swap { of, .. } if of.root() == Some(var) => state.has_mut = true,
        _ => {}
    }
    true
}

/// Whether `expr` is a steady field chain that never passes through an `any` trait object.
pub(super) fn is_steady_non_any(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Local(_) => !matches!(expr.ty.bare(), Type::Any(..)),
        ExprKind::Known(of) | ExprKind::Part { of, .. } => is_steady_non_any(of),
        ExprKind::Field { of, .. } => {
            !matches!(of.ty.bare(), Type::Any(..)) && is_steady_non_any(of)
        }
        _ => false,
    }
}

/// Whether `expr` is a strict field projection rooted at `var` (`cur.next`, `cur.left`, ...).
fn is_strict_field_of(expr: &Expr, var: VarId) -> bool {
    is_steady_non_any(expr) && expr.root() == Some(var) && has_field_step(expr)
}

/// Whether `expr` contains at least one field projection step.
fn has_field_step(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Field { .. } => true,
        ExprKind::Known(of) | ExprKind::Part { of, .. } => has_field_step(of),
        _ => false,
    }
}

/// Whether a root variable can be mutably borrowed (`mutable self`, `mutable`/`take` param, or local).
pub(super) fn is_mutable_root(role: Role) -> bool {
    matches!(role, Role::Me(Mode::Mutable) | Role::Param(Mode::Mutable | Mode::Take) | Role::Local)
}

/// Whether `stmt` (or any nested block) mentions `var` in any expression or binding target.
pub(super) fn mentions_var(stmt: &Stmt, var: VarId) -> bool {
    let target_hit = match &stmt.kind {
        StmtKind::Set { var: v, .. } | StmtKind::Declare(v) => *v == var,
        StmtKind::Unpack { slot, .. } => slot.vars().contains(&var),
        _ => false,
    };
    if target_hit || stmt.values().into_iter().any(|v| v.vars().contains(&var)) {
        return true;
    }
    stmt.blocks().into_iter().flatten().any(|sub| mentions_var(sub, var))
}

/// Whether `stmt` lets `var` escape directly as a value or captures `var` in a closure.
fn escapes_stmt(stmt: &Stmt, var: VarId) -> bool {
    let direct = match &stmt.kind {
        StmtKind::Return(Some(v)) | StmtKind::Put { value: v, .. } => is_direct_var(v, var),
        StmtKind::Set { var: target, value, .. } => *target != var && is_direct_var(value, var),
        StmtKind::Unpack { value, .. } => is_direct_var(value, var),
        _ => false,
    };
    direct || stmt.values().into_iter().any(|v| escapes_expr(v, var))
}

/// Whether an expression captures `var` in a closure or stores `var` directly in a container/call.
fn escapes_expr(expr: &Expr, var: VarId) -> bool {
    let mut escaped = false;
    expr.walk(&mut |one| escaped |= escapes_node(one, var));
    escaped
}

/// Whether a single AST node captures or stores `var` directly.
fn escapes_node(one: &Expr, var: VarId) -> bool {
    match &one.kind {
        ExprKind::Closure(c) => c.looks.iter().any(|e| e.vars().contains(&var)),
        ExprKind::Give(inner) => is_direct_var(inner, var),
        ExprKind::Dict(entries) => {
            entries.iter().any(|(k, v)| is_direct_var(k, var) || is_direct_var(v, var))
        }

        ExprKind::Make { args, .. }
        | ExprKind::Fields { args, .. }
        | ExprKind::Variant { args, .. }
        | ExprKind::List(args)
        | ExprKind::Tuple(args)
        | ExprKind::Set(args)
        | ExprKind::Spread(args)
        | ExprKind::Method { args, .. } => args.iter().any(|a| is_direct_var(a, var)),
        _ => false,
    }
}

/// Whether `expr` refers directly to `var` itself (unwrapping `Some`/`Known`/`AsAny`/`Open`).
fn is_direct_var(expr: &Expr, var: VarId) -> bool {
    match &expr.kind {
        ExprKind::Local(v) => *v == var,
        ExprKind::Some(inner)
        | ExprKind::Known(inner)
        | ExprKind::AsAny(inner)
        | ExprKind::Open { value: inner, .. } => is_direct_var(inner, var),
        _ => false,
    }
}
