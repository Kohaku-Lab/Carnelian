//! `xs.sort(key=..., reverse=...)`.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::statements::apart;
use crate::lower::values::{Lowered, Rep};
use crate::program::{Expr as Expression, ExprKind, Key, Sort, VarId};
use crate::source::Span;
use crate::types::builtins::Function;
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
        let closure = self.order_of_two(sort, is_copied, span);
        list.expr.method("sort_by", vec![closure])
    }

    /// `sorted(...)[0]`: a reference to the item that comes first, which needs no list in order.
    pub fn first_of(&mut self, sort: &Sort, span: Span) -> Option<(Expr, Rep)> {
        if sort.key.as_ref().is_some_and(|key| key.value.does_something()) {
            return None;
        }

        let closure = self.order_of_two(sort, sort.ty.is_plain(), span);
        if let ExprKind::Comprehension(made) = &sort.list.kind {
            let simple = match &sort.key {
                Some(key) => simple_key(&key.value, key.item),
                None => Self::simple_order(&sort.ty),
            };
            if simple
                && sort.reverse.as_ref().is_none_or(|rev| matches!(rev.kind, ExprKind::Bool(_)))
            {
                return Some(self.winner(made, closure, span));
            }
        }

        let list = self.read(&sort.list);
        let line = self.line(span);
        let first = self.help(Helper::First, vec![list, line, closure]);
        Some((if sort.ty.is_plain() { first.deref() } else { first }, Rep::Ref))
    }

    /// `|a, b| ...`, which says which of two items comes first.
    fn order_of_two(&mut self, sort: &Sort, is_copied: bool, span: Span) -> Expr {
        // What is compared, for either item.
        let (a, b) = (self.plan.free("a"), self.plan.free("b"));
        let ty = sort.key.as_ref().map_or(&sort.ty, |key| &key.value.ty);
        let value = match sort.key.as_ref().map(|key| (key.item, &key.value.kind)) {
            // Several values are compared one after the other, up to the first that differs.
            Some((item, ExprKind::Tuple(parts))) => {
                self.ordered_by(sort, item, parts, [&a, &b], span)
            }

            _ => {
                let (left, right) = (self.key_of(sort, &a), self.key_of(sort, &b));
                self.ordered(sort, &left, &right, ty, span)
            }
        };

        let params = [a, b].map(|name| item(sort, name, is_copied)).to_vec();
        Expr::Closure { params, value: Box::new(value) }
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
                label: None,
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

    /// The order of two items by each of these values, which are for the variable `item`.
    fn ordered_by(
        &mut self,
        sort: &Sort,
        item: VarId,
        parts: &[Expression],
        names: [&String; 2],
        span: Span,
    ) -> Expr {
        let orders = parts.iter().map(|part| {
            let [left, right] = names.map(|name| {
                let before = self.plan.rename(item, name.clone());
                let value = self.value(part);
                self.plan.rename(item, before);
                value
            });
            self.ordered(sort, &left, &right, &part.ty, span)
        });

        let orders: Vec<Expr> = orders.collect();
        let then = |all: Expr, next: Expr| {
            let closure = Expr::Closure { params: Vec::new(), value: Box::new(next) };
            all.method("then_with", vec![closure])
        };
        orders.into_iter().reduce(then).unwrap_or(Expr::Unit)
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

    /// Whether comparing items has no effects or failures of its own.
    pub fn simple_order(ty: &Type) -> bool {
        matches!(ty, Type::Int | Type::Str | Type::Bool | Type::Bytes)
            || matches!(ty, Type::Tuple(parts) if parts.iter().all(Self::simple_order))
    }

    /// The order of two values of type `ty`.
    pub fn compare(&mut self, left: &Lowered, right: &Lowered, ty: &Type, span: Span) -> Expr {
        let (left, right) = (left.clone(), right.clone());

        if *ty == Type::Float {
            let line = self.line(span);
            return self.help(Helper::Order, vec![left.expr, right.expr, line]);
        }

        // Where a float is among several values, each has an order of its own.
        if let Type::Tuple(parts) = ty {
            if parts.iter().any(has_float) {
                let part = |of: &Lowered, at: usize, ty: &Type| {
                    let field = Expr::Field { of: Box::new(of.expr.clone()), name: at.to_string() };
                    Lowered::new(field, if ty.is_plain() { Rep::Plain } else { Rep::Place })
                };
                let orders = parts.iter().enumerate().map(|(at, ty)| {
                    self.compare(&part(&left, at, ty), &part(&right, at, ty), ty, span)
                });

                let orders: Vec<Expr> = orders.collect();
                let then = |all: Expr, next: Expr| {
                    let closure = Expr::Closure { params: Vec::new(), value: Box::new(next) };
                    all.method("then_with", vec![closure])
                };
                return orders.into_iter().reduce(then).unwrap_or(Expr::Unit);
            }
        }

        if has_open(ty) {
            let line = self.line(span);
            let args = [left, right].map(|one| match one.rep {
                Rep::Plain => one.expr.borrow(),
                _ => one.read(),
            });
            let args = args.into_iter().chain([line]).collect();
            return self.help(Helper::OrderAny, args);
        }

        let right = match right.rep {
            Rep::Plain => right.expr.borrow(),
            _ => right.read(),
        };
        left.expr.method("cmp", vec![right])
    }
}

/// A key that only looks at the item, with no other effects or failures.
fn simple_key(value: &Expression, item: VarId) -> bool {
    if !Lowerer::simple_order(&value.ty) {
        return false;
    }

    match &value.kind {
        ExprKind::Tuple(parts) => parts.iter().all(|part| simple_key(part, item)),
        ExprKind::Builtin { function: Function::Len, args } => {
            args[0].is_direct() && args[0].root() == Some(item)
        }
        _ => value.is_direct() && value.root() == Some(item),
    }
}

/// Whether a float is in a value of this type, so that Rust has no order for it.
fn has_float(ty: &Type) -> bool {
    match ty {
        Type::Float => true,
        Type::Tuple(parts) => parts.iter().any(has_float),
        _ => false,
    }
}

/// Whether a type that is chosen later is in it, or one that says itself which of two comes first.
fn has_open(ty: &Type) -> bool {
    ty.has(&|one| {
        matches!(one, Type::Param(_) | Type::Class(..) | Type::Enum(_))
            || matches!(one, Type::Distinct(_, base) if !base.is_key())
    })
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
