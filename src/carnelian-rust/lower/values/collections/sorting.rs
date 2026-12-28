//! `xs.sort(key=..., reverse=...)`.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::statements::apart;
use crate::lower::values::{Lowered, Rep};
use crate::program::{ExprKind, Key, Sort};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// `list.sort_by(|a, b| ...)`. Items that are equal stay in their order.
    pub fn sort(&mut self, sort: &Sort, span: Span) -> Expr {
        let list = self.place(&sort.list);
        let holds_references = self.holds_references(&sort.list);
        self.in_order(sort, list, holds_references, span)
    }

    /// A new list with the same items in order.
    pub fn sorted(&mut self, sort: &Sort, span: Span) -> Expr {
        let name = self.plan.fresh("own");
        let value = self.owned(&sort.list);
        let kind =
            StmtKind::Let { mutable: true, name: name.clone(), ty: None, value: Some(value) };

        let own = Lowered::new(Expr::name(&name), Rep::Place);
        let sorted = self.in_order(sort, own, false, span);
        let mut lines = vec![kind];
        let (more, last) = apart(sorted);
        lines.extend(more);
        lines.push(StmtKind::Value(last));

        let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        Expr::Block { body, value: Box::new(Expr::Name(name)) }
    }

    /// Puts `list` in the order that `sort` asks for.
    fn in_order(&mut self, sort: &Sort, list: Lowered, holds_references: bool, span: Span) -> Expr {
        let is_copied = sort.ty.is_plain() || holds_references;
        if let Some(key) = sort.key.as_ref().filter(|key| key.value.does_something()) {
            return self.sort_by_keys(sort, key, list, is_copied, span);
        }

        // What is compared, for either item.
        let (a, b) = (self.plan.free("a"), self.plan.free("b"));
        let left = self.key_of(sort, &a);
        let right = self.key_of(sort, &b);
        let ty = sort.key.as_ref().map_or(&sort.ty, |key| &key.value.ty);

        let value = self.ordered(sort, &left, &right, ty, span);
        let params = [a, b].map(|name| item(sort, name, is_copied)).to_vec();
        let closure = Expr::Closure { params, value: Box::new(value) };
        list.expr.method("sort_by", vec![closure])
    }

    /// Works out every key once, from the first item to the last, and sorts by them.
    fn sort_by_keys(
        &mut self,
        sort: &Sort,
        key: &Key,
        list: Lowered,
        is_copied: bool,
        span: Span,
    ) -> Expr {
        let keys = self.plan.free("keys");
        let pattern = item(sort, self.plan.rust(key.item), is_copied);

        // The keys.
        let value = self.owned(&key.value);
        let push = Expr::Name(keys.clone()).method("push", vec![value]);
        let (name, value) = (keys.clone(), Some(Expr::NoItems));
        let begin = StmtKind::Let { mutable: true, name, ty: None, value };

        let line = |kind| Stmt { kind, span };
        let body = vec![
            line(begin),
            line(StmtKind::For {
                pattern,
                source: list.expr.clone().method("iter", vec![]),
                body: vec![line(StmtKind::Value(push))],
            }),
        ];

        // The order of two of them.
        let (a, b) = (self.plan.free("a"), self.plan.free("b"));
        let ty = &key.value.ty;
        let rep = if ty.is_plain() { Rep::Plain } else { Rep::Ref };
        let [left, right] = [&a, &b].map(|name| Lowered::new(Expr::Name(name.clone()), rep));
        let value = Box::new(self.ordered(sort, &left, &right, ty, span));
        let params = [a, b].map(|name| if ty.is_plain() { format!("&{name}") } else { name });

        let closure = Expr::Closure { params: params.to_vec(), value };
        let list = match list.rep {
            Rep::MutRef => list.expr,
            _ => Expr::BorrowMut(Box::new(list.expr)),
        };
        let value = self.help(Helper::SortByKeys, vec![list, Expr::Name(keys), closure]);
        Expr::Block { body, value: Box::new(value) }
    }

    /// The order of two values, turned around if the sort says so.
    fn ordered(
        &mut self,
        sort: &Sort,
        left: &Lowered,
        right: &Lowered,
        ty: &Type,
        span: Span,
    ) -> Expr {
        let upward = self.compare(left, right, ty, span);

        match sort.reverse.as_ref().map(|reverse| (reverse, &reverse.kind)) {
            None | Some((_, ExprKind::Bool(false))) => upward,
            Some((_, ExprKind::Bool(true))) => self.compare(right, left, ty, span),
            Some((reverse, _)) => Expr::Choose {
                condition: Box::new(self.plain(reverse)),
                yes: Box::new(self.compare(right, left, ty, span)),
                no: Box::new(upward),
            },
        }
    }

    /// What is compared for the item called `rust`.
    fn key_of(&mut self, sort: &Sort, rust: &str) -> Lowered {
        let Some(Key { item, value }) = &sort.key else {
            let rep = if sort.ty.is_plain() { Rep::Plain } else { Rep::Ref };
            return Lowered::new(Expr::Name(rust.to_owned()), rep);
        };

        let before = self.plan.rename(*item, rust.to_owned());
        let value = self.value(value);
        self.plan.rename(*item, before);
        value
    }

    /// The order of two values of type `ty`.
    pub fn compare(&mut self, left: &Lowered, right: &Lowered, ty: &Type, span: Span) -> Expr {
        let (left, right) = (left.clone(), right.clone());

        if *ty == Type::Float {
            let line = self.line(span);
            return self.help(Helper::Order, vec![left.expr, right.expr, line]);
        }

        let right = match right.rep {
            Rep::Plain => right.expr.borrow(),
            _ => right.read(),
        };
        left.expr.method("cmp", vec![right])
    }
}

/// The pattern for an item called `name`.
fn item(sort: &Sort, name: String, is_copied: bool) -> String {
    let is_used = match &sort.key {
        Some(key) => key.value.vars().contains(&key.item),
        None => true,
    };

    match (is_used, is_copied) {
        (false, _) => "_".to_owned(),
        (true, true) => format!("&{name}"),
        (true, false) => name,
    }
}
