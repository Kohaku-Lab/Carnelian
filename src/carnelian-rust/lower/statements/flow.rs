//! `if`, `while` and `for`.

use std::collections::HashSet;

use crate::lower::declarations::{asked_place, Lowerer};
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::name as rust_name;
use crate::lower::plan::every_value;
use crate::lower::statements::assign::unbox_option;
use crate::lower::values::Rep;
use crate::program::{self, Each, ExprKind, Relink};
use crate::source::Span;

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
    pub fn while_loop(
        &mut self,
        condition: &program::Expr,
        body: &[program::Stmt],
        span: Span,
    ) -> StmtKind {
        if let Some(relink) = self.plan.relinks.iter().find(|r| r.loop_span == span).cloned() {
            return self.relink_while(&relink, condition, body);
        }

        let condition = match self.plain(condition) {
            Expr::Bool(true) => None,
            condition => Some(condition),
        };
        let (label, body) = self.in_loop(body);
        StmtKind::While { label, condition, body }
    }

    /// Lowers a verified in-place linked-list relinking loop to `while let Some(mut node) = ...`.
    fn relink_while(
        &mut self,
        relink: &Relink,
        condition: &program::Expr,
        body: &[program::Stmt],
    ) -> StmtKind {
        let (ExprKind::IsNone { of: place, .. } | ExprKind::Truth(place)) = &condition.kind else {
            unreachable!("relink condition is checked")
        };
        let place_key = asked_place(place).expect("relink place is steady");
        let target = self.place(place).expr;
        let boxed = self.is_boxed_field(place);

        let taken = target.clone().method("take", vec![]);
        let src = if boxed { unbox_option(taken) } else { taken };
        let node = self.plan.fresh("node");
        let prev = self.asked.insert(place_key.clone(), (node.clone(), Rep::Place));

        let (prefix, tail) = body.split_at(body.len() - 4);
        let mut lines = self.block(prefix);
        self.restore_asked(vec![(place_key, prev)]);
        lines.extend(self.relink_tail(relink, &node, target, boxed, tail));

        let condition =
            Some(Expr::IsLet { pattern: format!("Some(mut {node})"), value: Box::new(src) });
        StmtKind::While { label: None, condition, body: lines }
    }

    /// Emits the 4 zero-clone pointer-reversal statements at the end of a relinking loop.
    fn relink_tail(
        &self,
        relink: &Relink,
        node: &str,
        target: Expr,
        boxed: bool,
        tail: &[program::Stmt],
    ) -> Vec<Stmt> {
        let rest_name = self.plan.rust(relink.rest);
        let acc_name = self.plan.rust(relink.acc);
        let field_name = rust_name(&relink.field);
        let node_field =
            || Expr::Field { of: Box::new(Expr::Name(node.to_owned())), name: field_name.clone() };

        let s1 = StmtKind::Let {
            mutable: false,
            name: rest_name.clone(),
            ty: None,
            value: Some(unbox_option(node_field().method("take", vec![]))),
        };

        let s2 = StmtKind::Assign {
            place: node_field(),
            value: Expr::Name(acc_name.clone()).method("map", vec![Expr::name("Box::new")]),
        };
        let s3 = StmtKind::Assign {
            place: Expr::Name(acc_name),
            value: Expr::call("Some", Expr::Name(node.to_owned())),
        };

        let rest_val = match boxed {
            true => Expr::Name(rest_name).method("map", vec![Expr::name("Box::new")]),
            false => Expr::Name(rest_name),
        };
        let s4 = StmtKind::Assign { place: target, value: rest_val };
        [s1, s2, s3, s4]
            .into_iter()
            .zip(tail)
            .map(|(kind, s)| Stmt { kind, span: s.span })
            .collect()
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
                program::StmtKind::Set { var, value, is_first } => {
                    let kind = program::ExprKind::Local(*var);
                    found.push(program::Expr { kind, ty: value.ty.clone(), span: value.span });
                    if *is_first && self.plan.cursors.contains(var) {
                        found.push(value.clone());
                    }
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
