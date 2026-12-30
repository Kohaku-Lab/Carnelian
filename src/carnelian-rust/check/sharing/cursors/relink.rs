//! Detection of in-place linked-list relinking loops (`while place is not None: ...`).

use crate::check::checker::Checker;
use crate::check::flow::{canonical_place, KnownPlace};
use crate::check::sharing::cursors::relink_safe::{
    acc_starts_none, after_take_safe, expr_after_take_ok, match_step4, prefix_is_safe,
    while_some_place,
};
use crate::check::sharing::cursors::{is_mutable_root, is_steady_non_any};
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::types::Type;

/// Site-keyed attachment mode for a verified relinking loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelinkStepSpec {
    /// Unconditional 4-step tail (`rest = p.f; p.f = acc; acc = p; p = rest`).
    Always { acc_site: usize },
    /// Conditional 3-step tail (`rest = p.f; if cond: ... else: ...; p = rest`).
    Branch { then_site: Option<usize>, else_site: Option<usize> },
}

/// Site-keyed plan for an in-place linked-list relinking loop discovered across check passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkSpec {
    pub loop_span: Span,
    pub take_site: Option<usize>,
    pub field: String,
    pub rest_site: usize,
    pub step: RelinkStepSpec,
}

impl RelinkSpec {
    /// Distinct accumulator variable sites written by this relinking loop.
    pub fn acc_sites(&self) -> Vec<usize> {
        let mut sites = Vec::new();
        match self.step {
            RelinkStepSpec::Always { acc_site } => sites.push(acc_site),
            RelinkStepSpec::Branch { then_site, else_site } => {
                sites.extend(then_site);
                if let Some(site) = else_site.filter(|s| !sites.contains(s)) {
                    sites.push(site);
                }
            }
        }
        sites
    }
}

/// Matched tail of a relinking loop (either unconditional 4 statements or conditional 3 statements).
struct TailMatch {
    len: usize,
    field: String,
    rest: VarId,
    accs: Vec<VarId>,
    step: RelinkStepSpec,
}

impl Checker {
    /// Finds in-place linked-list relinking loops that can be lowered safely via `.take()`.
    pub fn find_relinks(&mut self, lines: &[Stmt]) {
        if self.by_steps {
            return;
        }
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

    /// Checks whether `block[idx]` is a safe unconditional or conditional relinking loop.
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
        if !is_mutable_root(self.vars[place_key.var].role) {
            return None;
        }

        let matched = self
            .match_always_tail(class, &place.ty, &place_key, body)
            .or_else(|| self.match_branch_tail(class, &place.ty, &place_key, body))?;
        let prefix = &body[..body.len() - matched.len];
        let accs_ok = matched.accs.iter().all(|acc| acc_starts_none(&block[..idx], *acc));
        if !accs_ok || !prefix_is_safe(prefix, &place_key, &matched.accs) {
            return None;
        }

        let take_site = match place_key.fields.is_empty() {
            true => self.check_take_init(block, idx, place_key.var, body)?,
            false => None,
        };

        Some(RelinkSpec {
            loop_span,
            take_site,
            field: matched.field,
            rest_site: self.vars[matched.rest].site,
            step: matched.step,
        })
    }

    /// Matches the canonical 4-step unconditional rotation at the end of `body`.
    fn match_always_tail(
        &self,
        class: &str,
        place_ty: &Type,
        place_key: &KnownPlace,
        body: &[Stmt],
    ) -> Option<TailMatch> {
        let tail = body.get(body.len().checked_sub(4)?..)?;
        let [s1, s2, s3, s4] = tail else { return None };

        let (rest, field) = self.match_step1(class, place_key, s1)?;
        let acc = self.match_attach(place_ty, place_key, &field, rest, s2, s3)?;
        if !match_step4(place_key, rest, s4) {
            return None;
        }

        let step = RelinkStepSpec::Always { acc_site: self.vars[acc].site };
        Some(TailMatch { len: 4, field, rest, accs: vec![acc], step })
    }

    /// Matches a 3-step conditional relinking tail (`rest = p.f; if cond: ...; p = rest`).
    fn match_branch_tail(
        &self,
        class: &str,
        place_ty: &Type,
        place_key: &KnownPlace,
        body: &[Stmt],
    ) -> Option<TailMatch> {
        let tail = body.get(body.len().checked_sub(3)?..)?;
        let [s1, s_if, s4] = tail else { return None };

        let (rest, field) = self.match_step1(class, place_key, s1)?;
        if !match_step4(place_key, rest, s4) {
            return None;
        }

        let StmtKind::If { condition, body: then_b, otherwise: else_b } = &s_if.kind else {
            return None;
        };
        if !expr_after_take_ok(condition, place_key, &field) {
            return None;
        }

        let (then_pre, then_acc) =
            self.split_branch_attach(place_ty, place_key, &field, rest, then_b);
        let (else_pre, else_acc) =
            self.split_branch_attach(place_ty, place_key, &field, rest, else_b);
        if then_acc.is_none() && else_acc.is_none() {
            return None;
        }

        let mut accs: Vec<VarId> = then_acc.into_iter().collect();
        if let Some(acc) = else_acc.filter(|a| !accs.contains(a)) {
            accs.push(acc);
        }
        if !after_take_safe(then_pre, place_key, &field, rest, &accs)
            || !after_take_safe(else_pre, place_key, &field, rest, &accs)
            || condition.vars().iter().any(|v| accs.contains(v))
        {
            return None;
        }

        let step = RelinkStepSpec::Branch {
            then_site: then_acc.map(|v| self.vars[v].site),
            else_site: else_acc.map(|v| self.vars[v].site),
        };
        Some(TailMatch { len: 3, field, rest, accs, step })
    }

    /// Splits a branch into `(prefix, Some(acc))` when it ends with `p.f = acc; acc = p`.
    fn split_branch_attach<'a>(
        &self,
        place_ty: &Type,
        place_key: &KnownPlace,
        field: &str,
        rest: VarId,
        branch: &'a [Stmt],
    ) -> (&'a [Stmt], Option<VarId>) {
        if branch.len() >= 2 {
            let (pre, end) = branch.split_at(branch.len() - 2);
            if let Some(acc) = self.match_attach(place_ty, place_key, field, rest, &end[0], &end[1])
            {
                return (pre, Some(acc));
            }
        }
        (branch, None)
    }

    /// Matches step 1 (`rest = place.<field>`) for a self-boxed field.
    fn match_step1(
        &self,
        class: &str,
        place_key: &KnownPlace,
        s1: &Stmt,
    ) -> Option<(VarId, String)> {
        let StmtKind::Set { var: rest, value: v1, is_first: true } = &s1.kind else { return None };
        let ExprKind::Field { of: of1, name: field } = &v1.kind else { return None };
        let ok = canonical_place(of1).as_ref() == Some(place_key)
            && self.is_self_boxed_field(class, field);
        ok.then(|| (*rest, field.clone()))
    }

    /// Matches the 2-statement attachment pair `place.<field> = acc; acc = place`.
    fn match_attach(
        &self,
        place_ty: &Type,
        place_key: &KnownPlace,
        field: &str,
        rest: VarId,
        s2: &Stmt,
        s3: &Stmt,
    ) -> Option<VarId> {
        let StmtKind::Put { place: p2, value: v2 } = &s2.kind else { return None };
        let ExprKind::Field { of: of2, name: field2 } = &p2.kind else { return None };
        let ExprKind::Local(acc) = v2.kind else { return None };
        if canonical_place(of2).as_ref() != Some(place_key)
            || field2 != field
            || acc == rest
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
        (*acc2 == acc && canonical_place(of3).as_ref() == Some(place_key)).then_some(acc)
    }

    /// Whether `class.field` is a self-referential boxed field (`Option<Box<Self>>`).
    fn is_self_boxed_field(&self, class: &str, field: &str) -> bool {
        let Some(head) = self.heads.get(class) else { return false };
        head.params.iter().any(|p| p.name == field && p.boxed && p.ty.bare().key() == Some(class))
    }
}
