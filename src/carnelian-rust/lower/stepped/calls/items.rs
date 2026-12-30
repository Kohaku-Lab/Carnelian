//! What is in something, one item after the other or in order.

use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::stepped::Stepped;
use crate::steps::{Seen, Slot};
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The next item of something that is gone through.
    pub fn next(
        &mut self,
        walk: Slot,
        fails: bool,
        shape: Option<&crate::imports::Shape>,
        ty: &Type,
    ) -> (Expr, super::Keeps) {
        let iterator = match self.files.get(&walk).copied() {
            Some(file) => {
                let file = Expr::Name(self.name(file)).method("borrow_mut", vec![]).deref();
                self.low.help(Helper::Lines, vec![Expr::BorrowMut(Box::new(file))])
            }
            None if crate::lower::stepped::is_pointer(&self.body.slots[walk]) => self.changed(walk),
            None => Expr::Name(self.name(walk)),
        };

        let next = iterator.method("next", vec![]);
        let made = if fails { next.method("transpose", vec![]) } else { next };
        let Some(item) = shape else { return (made, Box::new(|one| one)) };
        let shape = crate::imports::Shape::Maybe(Box::new(item.clone()));
        (made, self.received(&shape, ty))
    }

    /// The way through a dict or a set.
    pub fn walk(&mut self, of: Slot) -> Expr {
        if self.is_own(of) {
            return Expr::Name(self.name(of)).method("into_iter", vec![]);
        }
        self.low.plain(&self.local(of)).method("walk", vec![])
    }

    /// The next entry of a dict or a set, as long as none came or went.
    pub fn entry(&mut self, walk: Slot, of: Slot, seen: Seen) -> Expr {
        let copy = |name: &str, ty: &Type| match ty.is_plain() {
            true => format!("*{name}"),
            false => format!("{name}.clone()"),
        };

        let gives = match (self.body.slots[of].ty.bare(), seen) {
            (Type::Set(item), _) => format!("|one| {}", copy("one", item)),
            (Type::Dict(key, _), Seen::Keys) => format!("|(key, _)| {}", copy("key", key)),
            (Type::Dict(_, value), Seen::Values) => {
                format!("|(_, value)| {}", copy("value", value))
            }
            (Type::Dict(key, value), Seen::Pairs) => {
                format!("|(key, value)| ({}, {})", copy("key", key), copy("value", value))
            }
            _ => return self.no_rust("going through this"),
        };

        let walk = Expr::BorrowMut(Box::new(Expr::Name(self.name(walk))));
        let next = self.low.plain(&self.local(of)).method("next_of", vec![walk]);
        let args = vec![next, self.low.line(self.span)];
        self.low.help(Helper::Unchanged, args).method("map", vec![Expr::name(&gives)])
    }

    /// What is in something now, as a new list.
    pub fn items(&mut self, of: Slot) -> Option<Expr> {
        let ty = self.body.slots[of].ty.clone();
        let value = self.local(of);
        let held = self.low.plain(&value);
        let all = "collect::<Vec<_>>";

        Some(match &ty {
            Type::List(_) => self.copied(of),
            Type::Set(_) => {
                held.method("iter", vec![]).method("cloned", vec![]).method(all, vec![])
            }
            Type::Dict(..) => {
                held.method("keys", vec![]).method("cloned", vec![]).method(all, vec![])
            }

            Type::Str => {
                let text = self.low.read(&value);
                let copies = Expr::name("str::to_owned");
                let chars = self.low.help(Helper::Chars, vec![text]);
                chars.method("map", vec![copies]).method(all, vec![])
            }

            Type::Bytes => {
                let numbers = Expr::name("|one| i64::from(*one)");
                held.method("iter", vec![]).method("map", vec![numbers]).method(all, vec![])
            }
            _ => return None,
        })
    }

    /// Brings a list into order. The keys are there already, so that nothing of the program runs meanwhile.
    pub fn order(&mut self, args: &[Slot], by_keys: bool, has_reverse: bool) -> StmtKind {
        let list = self.changed(args[0]);
        let of = if by_keys { args[1] } else { args[0] };
        let Type::List(item) = self.body.slots[of].ty.clone() else {
            return StmtKind::Value(self.no_rust("this order"));
        };

        let line = self.low.line(self.span);
        let mut two = |a: &str, b: &str| {
            let [a, b] = [a, b].map(Expr::name);
            match &*item {
                Type::Float => {
                    self.low.help(Helper::Order, vec![a.deref(), b.deref(), line.clone()])
                }
                ty if ty.is_plain() || *ty == Type::Str => a.method("cmp", vec![b]),
                _ => self.low.help(Helper::OrderAny, vec![a, b, line.clone()]),
            }
        };
        let (upward, downward) = (two("a", "b"), two("b", "a"));

        let value = Box::new(match has_reverse {
            true => Expr::Choose {
                condition: Box::new(Expr::Name(self.name(args[args.len() - 1]))),
                yes: Box::new(downward),
                no: Box::new(upward),
            },
            false => upward,
        });
        let order = Expr::Closure { params: vec!["a".to_owned(), "b".to_owned()], value };
        if !by_keys {
            return StmtKind::Value(list.method("sort_by", vec![order]));
        }

        let keys = Expr::Name(self.name(args[1])).method("borrow", vec![]).method("clone", vec![]);
        let list = self.changed_there(args[0]);
        StmtKind::Value(self.low.help(Helper::SortByKeys, vec![list, keys, order]))
    }
}
