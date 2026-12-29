//! Comprehensions that build one result instead of a list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::collections::comprehensions::{in_a_block, new};
use crate::lower::values::Rep;
use crate::program::{self, Comprehension, ExprKind, Source};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// Adds each accepted number to a running sum.
    pub fn total(&mut self, made: &Comprehension, span: Span) -> Expr {
        let sum = self.plan.free("total");
        let (helper, args) = match made.element.ty {
            Type::Int => (Helper::Total, vec![self.line(span)]),
            _ => (Helper::TotalFloats, vec![]),
        };

        let start = new(&sum, self.help(helper, vec![]));
        let turns = self.reduce(made, |this| {
            let number = this.plain(&made.element);
            vec![StmtKind::Value(Expr::name(&sum).method("add", vec![number]))]
        });
        let finish = Expr::Name(sum).method("finish", args);
        in_a_block(vec![start, turns], finish, span)
    }

    /// Keeps the first item that wins in the given order.
    pub fn winner(&mut self, made: &Comprehension, mut order: Expr, span: Span) -> (Expr, Rep) {
        let best = self.plan.free("best");
        self.needs(Helper::Best);
        let mut ty = owned(&made.element.ty);
        let mut rep = if made.element.ty.is_plain() { Rep::Plain } else { Rep::New };

        let turns = self.reduce(made, |this| {
            let next = if this.lends_item(made) {
                if let Expr::Closure { params, .. } = &mut order {
                    params.iter_mut().for_each(|name| name.insert(0, '&'));
                }
                rep = Rep::Ref;
                ty.insert(0, '&');
                this.plain(&made.element)
            } else {
                this.owned(&made.element)
            };

            vec![StmtKind::Value(Expr::name(&best).method("consider", vec![next, order]))]
        });

        let begin = Expr::HelpAs { helper: Helper::Best, ty, args: Vec::new() };
        let start = new(&best, begin);
        let finish = Expr::Name(best).method("finish", vec![self.line(span)]);
        (in_a_block(vec![start, turns], finish, span), rep)
    }

    /// Whether a candidate for a minimum or maximum still belongs to a list after the loop.
    fn lends_item(&self, made: &Comprehension) -> bool {
        let Source::List(of) = &made.each.source else { return false };
        let ExprKind::Local(item) = made.element.kind else { return false };

        matches!(of.kind, ExprKind::Local(_))
            && made.each.items == [item]
            && self.reps[item] == Rep::Ref
    }

    /// Appends each text to the answer with a separator between successive texts.
    pub fn join_texts(&mut self, of: &program::Expr, made: &Comprehension, span: Span) -> Expr {
        let out = self.plan.free("joined");
        let mut lines = Vec::new();

        let separator = match &of.kind {
            ExprKind::Text(text) if text.is_empty() => None,
            ExprKind::Text(text) => Some(Expr::Text(text.clone())),
            ExprKind::Local(_) | ExprKind::Const(_) => Some(self.read(of)),
            _ => {
                let name = self.plan.free("separator");
                let value = Some(self.owned(of));
                lines.push(StmtKind::Let { name: name.clone(), value, mutable: false, ty: None });
                Some(Expr::Name(name).borrow())
            }
        };

        let empty = Expr::Call { function: "String::new".to_owned(), args: vec![] };
        lines.push(new(&out, empty));
        let append = |text| StmtKind::Value(Expr::name(&out).method("push_str", vec![text]));
        let mut body = Vec::new();
        if let Some(text) = separator {
            let first = self.plan.free("first");
            lines.push(new(&first, Expr::Bool(true)));
            let condition = Expr::name(&first).turned();
            let more = vec![Stmt { kind: append(text), span }];
            body.push(StmtKind::If { condition, body: more, otherwise: vec![] });
            body.push(StmtKind::Assign { place: Expr::Name(first), value: Expr::Bool(false) });
        }

        lines.push(self.reduce(made, |this| {
            body.push(append(this.read(&made.element)));
            body
        }));
        in_a_block(lines, Expr::Name(out), span)
    }

    /// The loop that updates a result for each accepted element.
    fn reduce(
        &mut self,
        made: &Comprehension,
        steps: impl FnOnce(&mut Self) -> Vec<StmtKind>,
    ) -> StmtKind {
        let (pattern, source) = self.walk_for(&made.each, &[&made.element]);
        let first = std::mem::take(&mut self.first);
        let span = made.element.span;

        let lines = steps(self).into_iter().map(|kind| Stmt { kind, span }).collect();
        let body = self.when(&made.each.conditions, lines);
        let body = Self::with_first(first, body, span);
        StmtKind::For { label: None, pattern, source, body }
    }
}
