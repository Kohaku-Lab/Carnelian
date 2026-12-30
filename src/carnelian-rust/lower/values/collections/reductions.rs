//! Comprehensions that build one result instead of a list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::collections::comprehensions::{in_a_block, new};
use crate::lower::values::Rep;
use crate::program::{self, Comprehension, ExprKind, Op, Source};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `len(of)`, streaming comprehensions and borrowing set items when possible.
    pub fn len(&mut self, of: &program::Expr) -> Expr {
        match &of.kind {
            ExprKind::Comprehension(made) => return self.count(made, of.span),
            ExprKind::SetComprehension(made) => {
                if let Some(counted) = self.count_unique(made, of.span) {
                    return counted;
                }
            }

            ExprKind::List(items) if items.iter().all(|one| !one.may_act_or_stop()) => {
                if items.iter().all(|one| matches!(one.kind, ExprKind::Nothing)) {
                    return Expr::Int(items.len() as i64);
                }
                let refs = items.iter().map(|one| self.read_exactly(one)).collect();
                return Expr::Array(refs).method("len", vec![]).cast("i64");
            }

            ExprKind::Method { method: Method::Chars, of: text, .. } if text.ty == Type::Str => {
                return self
                    .plain(text)
                    .method("chars", vec![])
                    .method("count", vec![])
                    .cast("i64");
            }
            _ => {}
        }

        let list = self.looked_through(of);
        let count = match of.ty {
            Type::Str => list.method("chars", vec![]).method("count", vec![]),
            _ => list.method("len", vec![]),
        };
        count.cast("i64")
    }

    /// Counts accepted elements of a comprehension without building a list.
    fn count(&mut self, made: &Comprehension, span: Span) -> Expr {
        let count = self.plan.free("count");
        let start = new(&count, Expr::Name("0_i64".to_owned()));
        let needs_element = made.element.may_act_or_stop();
        let used: Vec<&program::Expr> =
            needs_element.then_some(&made.element).into_iter().collect();

        let turns = self.turns(&made.each, &used, span, None, |this| {
            let mut body = Vec::new();
            if needs_element {
                let element = this.plain(&made.element);
                let step = match made.element.ty {
                    Type::None => StmtKind::Value(element),
                    _ => StmtKind::Unused(element),
                };
                body.push(step);
            }

            let next = Expr::binary(Expr::name(&count), Sign::Op(Op::Add), Expr::Int(1));
            body.push(StmtKind::Assign { place: Expr::name(&count), value: next });
            body
        });
        in_a_block(vec![start, turns], Expr::Name(count), span)
    }

    /// Counts distinct elements of a set comprehension by borrowing into a `HashSet` when safe.
    fn count_unique(&mut self, made: &Comprehension, span: Span) -> Option<Expr> {
        if made.each.next.is_some() || made.element.ty.is_plain() {
            return None;
        }
        let [item] = made.each.items.as_slice() else {
            return None;
        };
        if self.plan.changes(*item) || !is_borrowed_from(&made.element, *item) {
            return None;
        }
        if !source_stays(&made.each.source) {
            return None;
        }

        let seen = self.plan.free("seen");
        let empty =
            Expr::Call { function: "std::collections::HashSet::new".to_owned(), args: vec![] };
        let start = new(&seen, empty);
        let turns = self.reduce(made, |this| {
            let value = this.read_exactly(&made.element);
            vec![StmtKind::Value(Expr::name(&seen).method("insert", vec![value]))]
        });
        let finish = Expr::Name(seen).method("len", vec![]).cast("i64");
        Some(in_a_block(vec![start, turns], finish, span))
    }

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

        made.each.next.is_none()
            && matches!(of.kind, ExprKind::Local(_))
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
            ExprKind::Local(_) | ExprKind::Const(_) | ExprKind::ClassConst { .. } => {
                Some(self.read(of))
            }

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
        self.turns(&made.each, &[&made.element], made.element.span, None, steps)
    }
}

/// Whether `expr` reads `item` directly or a field of `item`, without creating a temporary.
fn is_borrowed_from(expr: &program::Expr, item: program::VarId) -> bool {
    match &expr.kind {
        ExprKind::Local(var) => *var == item,
        ExprKind::Field { of, .. } | ExprKind::Part { of, .. } => is_borrowed_from(of, item),
        _ => false,
    }
}

/// Whether every value iterated by `source` stays alive past the comprehension loop.
fn source_stays(source: &Source) -> bool {
    let is_named = |of: &program::Expr| {
        of.root().is_some() || matches!(of.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. })
    };
    let stays = |of: &program::Expr| match &of.kind {
        ExprKind::Method { method: Method::Chars, of: inner, .. } if inner.ty == Type::Str => {
            is_named(inner)
        }
        _ => is_named(of),
    };

    match source {
        Source::List(of)
        | Source::Set(of)
        | Source::Chars(of)
        | Source::Keys(of)
        | Source::Values(of) => stays(of),
        _ => false,
    }
}
