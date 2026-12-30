//! `if`, `while` and `for`.

use std::collections::HashSet;

use crate::lower::declarations::{asked_place, Lowerer};
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::name as rust_name;
use crate::lower::plan::every_value;
use crate::lower::statements::assign::unbox_option;
use crate::lower::values::Rep;
use crate::program::{self, Each, ExprKind, Relink, RelinkStep, VarId};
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

        let step_len = match relink.step {
            RelinkStep::Always { .. } => 4,
            RelinkStep::Branch { .. } => 3,
        };
        let (prefix, tail) = body.split_at(body.len() - step_len);
        let mut lines = self.block(prefix);
        lines.extend(self.relink_tail(relink, &node, target, boxed, tail));
        self.restore_asked(vec![(place_key, prev)]);

        let condition =
            Some(Expr::IsLet { pattern: format!("Some(mut {node})"), value: Box::new(src) });
        StmtKind::While { label: None, condition, body: lines }
    }

    /// Emits the zero-clone pointer-relinking tail (unconditional or conditional).
    fn relink_tail(
        &mut self,
        relink: &Relink,
        node: &str,
        target: Expr,
        boxed: bool,
        tail: &[program::Stmt],
    ) -> Vec<Stmt> {
        let rest_name = self.plan.rust(relink.rest);
        let field_name = rust_name(&relink.field);
        let take_next =
            Expr::Field { of: Box::new(Expr::Name(node.to_owned())), name: field_name.clone() }
                .method("take", vec![]);

        let mut lines = vec![Stmt {
            kind: StmtKind::Let {
                mutable: false,
                name: rest_name.clone(),
                ty: None,
                value: Some(unbox_option(take_next)),
            },
            span: tail[0].span,
        }];

        match relink.step {
            RelinkStep::Always { acc } => {
                lines.extend(self.relink_attach(acc, node, &field_name, &tail[1..3]));
            }
            RelinkStep::Branch { then_acc, else_acc } => {
                let program::StmtKind::If { condition, body, otherwise } = &tail[1].kind else {
                    unreachable!("branch relink has an `if` statement")
                };

                let cond = self.plain(condition);
                let then_body = self.relink_branch(body, then_acc, node, &field_name);
                let else_body = self.relink_branch(otherwise, else_acc, node, &field_name);
                lines.push(Stmt {
                    kind: StmtKind::If { condition: cond, body: then_body, otherwise: else_body },
                    span: tail[1].span,
                });
            }
        }

        let rest_val = match boxed {
            true => Expr::Name(rest_name).method("map", vec![Expr::name("Box::new")]),
            false => Expr::Name(rest_name),
        };
        lines.push(Stmt {
            kind: StmtKind::Assign { place: target, value: rest_val },
            span: tail.last().expect("relink tail non-empty").span,
        });
        lines
    }

    /// Lowers one branch of a conditional relinking `if`/`else`.
    fn relink_branch(
        &mut self,
        branch: &[program::Stmt],
        acc: Option<VarId>,
        node: &str,
        field_name: &str,
    ) -> Vec<Stmt> {
        let Some(acc) = acc else {
            return self.block(branch);
        };
        let (pre, end) = branch.split_at(branch.len() - 2);
        let mut lines = self.block(pre);
        lines.extend(self.relink_attach(acc, node, field_name, end));
        lines
    }

    /// Emits `node.<field> = acc.map(Box::new); acc = Some(node);`.
    fn relink_attach(
        &self,
        acc: VarId,
        node: &str,
        field_name: &str,
        pair: &[program::Stmt],
    ) -> [Stmt; 2] {
        let acc_name = self.plan.rust(acc);
        let place =
            Expr::Field { of: Box::new(Expr::Name(node.to_owned())), name: field_name.to_owned() };
        let link = StmtKind::Assign {
            place,
            value: Expr::Name(acc_name.clone()).method("map", vec![Expr::name("Box::new")]),
        };
        let push = StmtKind::Assign {
            place: Expr::Name(acc_name),
            value: Expr::call("Some", Expr::Name(node.to_owned())),
        };
        [Stmt { kind: link, span: pair[0].span }, Stmt { kind: push, span: pair[1].span }]
    }

    /// `for pattern in source { body }`.
    pub fn for_loop(&mut self, each: &Each, body: &[program::Stmt]) -> StmtKind {
        if let Some(update) = self.entry_update(each, body) {
            return update;
        }
        let mut used = HashSet::new();
        every_value(body, &mut |value| used.extend(value.vars()));
        let changed = self.changed_in(body);

        let (pattern, source) = self.walk(each, &used, &changed);
        let first = std::mem::take(&mut self.first);
        let (label, body) = self.in_loop(body);
        let body = Self::with_first(first, body, each.source_span());
        StmtKind::For { label, pattern, source, body }
    }

    /// `for k, v in d.items(): d[k] = f(v)` updates the current value directly.
    fn entry_update(&mut self, each: &Each, body: &[program::Stmt]) -> Option<StmtKind> {
        let program::Source::Items(dict) = &each.source else { return None };
        let [key, item] = each.items.as_slice() else { return None };
        let [line] = body else { return None };
        let program::StmtKind::Put { place, value } = &line.kind else { return None };
        let ExprKind::Entry { of, key: index } = &place.kind else { return None };
        let ExprKind::Local(owner) = dict.kind else { return None };
        if !matches!(of.kind, ExprKind::Local(var) if var == owner)
            || !matches!(index.kind, ExprKind::Local(var) if var == *key)
        {
            return None;
        }

        let used = value.vars();
        if self.reps[*item] != Rep::Plain || used.len() != 1 || !used.contains(item) {
            return None;
        }

        self.derefs.insert(*item);
        let pattern = self.plan.rust(*item);
        let place = Expr::Name(pattern.clone()).deref();
        let kind = StmtKind::Assign { place, value: self.owned(value) };
        let body = vec![Stmt { kind, span: line.span }];
        let source = self.place(dict).expr.method("values_mut", vec![]);
        Some(StmtKind::For { label: None, pattern, source, body })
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
