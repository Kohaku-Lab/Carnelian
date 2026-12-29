//! `if`, `while` and `for`.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::plan::every_value;
use crate::program::{self, Each};

impl Lowerer<'_> {
    /// `if condition { body } else { otherwise }`.
    pub fn branches(
        &mut self,
        condition: &program::Expr,
        body: &[program::Stmt],
        otherwise: &[program::Stmt],
    ) -> StmtKind {
        if let Some((condition, body)) = self.if_some(condition, body) {
            let otherwise = self.block(otherwise);
            return StmtKind::If { condition, body, otherwise };
        }

        if !otherwise.is_empty() {
            if let Some((condition, then_body)) = self.if_none_else(condition, otherwise) {
                let else_body = self.block(body);
                return StmtKind::If { condition, body: then_body, otherwise: else_body };
            }
        }

        let (condition, body, otherwise) =
            (self.plain(condition), self.block(body), self.block(otherwise));
        StmtKind::If { condition, body, otherwise }
    }

    /// `while condition { body }`.
    pub fn while_loop(&mut self, condition: &program::Expr, body: &[program::Stmt]) -> StmtKind {
        let condition = match self.plain(condition) {
            Expr::Bool(true) => None,
            condition => Some(condition),
        };
        let (label, body) = self.in_loop(body);
        StmtKind::While { label, condition, body }
    }

    /// `for pattern in source { body }`.
    pub fn for_loop(&mut self, each: &Each, body: &[program::Stmt]) -> StmtKind {
        let mut used = HashSet::new();
        every_value(body, &mut |value| used.extend(value.vars()));
        let changed = self.changed_in(body);

        let (pattern, source) = self.walk(each, &used, &changed);
        let first = std::mem::take(&mut self.first);
        let (label, body) = self.in_loop(body);
        let body = Self::with_first(first, body, each.source_span());
        StmtKind::For { label, pattern, source, body }
    }

    /// Lines inside of these conditions.
    pub fn when(&mut self, conditions: &[program::Expr], lines: Vec<Stmt>) -> Vec<Stmt> {
        let mut body = lines;

        for condition in conditions.iter().rev() {
            let (span, otherwise) = (condition.span, Vec::new());
            let kind = StmtKind::If { condition: self.plain(condition), body, otherwise };
            body = vec![Stmt { kind, span }];
        }
        body
    }

    /// The places that these lines change, or give another value.
    pub fn changed_in(&self, lines: &[program::Stmt]) -> Vec<program::Expr> {
        let mut found = Vec::new();

        for line in lines {
            match &line.kind {
                program::StmtKind::Set { var, value, .. } => {
                    let kind = program::ExprKind::Local(*var);
                    found.push(program::Expr { kind, ty: value.ty.clone(), span: value.span });
                }
                program::StmtKind::Put { place, .. } | program::StmtKind::Delete(place) => {
                    found.push(place.clone());
                }
                program::StmtKind::Swap { of, .. } => found.push(of.clone()),

                program::StmtKind::For { each, .. }
                    if each.items.iter().any(|item| self.plan.changes(*item)) =>
                {
                    found.extend(each.source.values().into_iter().cloned());
                }

                program::StmtKind::Match { subject, arms } => {
                    let mut vars = arms.iter().flat_map(|arm| arm.case.vars());
                    if vars.any(|var| self.plan.changes(var)) {
                        found.push(subject.clone());
                    }
                }
                _ => {}
            }

            let changed = line.values().into_iter().flat_map(program::Expr::changed_places);
            found.extend(changed.cloned());
            line.blocks().into_iter().for_each(|block| found.extend(self.changed_in(block)));
        }
        found
    }
}
