//! What is in something, one item after the other or in order.

use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::stepped::{no_rust, Stepped};
use crate::steps::{Seen, Slot};
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The next item of something that is gone through.
    pub fn next(&mut self, walk: Slot) -> Expr {
        match self.files.get(&walk).copied() {
            Some(file) => {
                let file = Expr::Name(self.name(file)).method("borrow_mut", vec![]).deref();
                let lines = self.low.help(Helper::Lines, vec![Expr::BorrowMut(Box::new(file))]);
                lines.method("next", vec![]).method("transpose", vec![])
            }
            None => Expr::Name(self.name(walk)).method("next", vec![]),
        }
    }

    /// What is in something now, as a new list.
    pub fn items(&mut self, of: Slot, seen: Seen) -> Option<Expr> {
        let ty = self.body.slots[of].ty.clone();
        let value = self.local(of);
        let held = self.low.plain(&value);
        let all = "collect::<Vec<_>>";

        Some(match (&ty, seen) {
            (Type::List(_), _) => held.method("clone", vec![]),
            (Type::Set(_), _) => {
                held.method("iter", vec![]).method("cloned", vec![]).method(all, vec![])
            }
            (Type::Dict(..), Seen::Values) => {
                held.method("values", vec![]).method("cloned", vec![]).method(all, vec![])
            }

            (Type::Dict(..), Seen::Pairs) => {
                let copies = Expr::name("|(key, value)| (key.clone(), value.clone())");
                held.method("iter", vec![]).method("map", vec![copies]).method(all, vec![])
            }
            (Type::Dict(..), _) => {
                held.method("keys", vec![]).method("cloned", vec![]).method(all, vec![])
            }

            (Type::Str, _) => {
                let text = self.low.read(&value);
                let copies = Expr::name("str::to_owned");
                let chars = self.low.help(Helper::Chars, vec![text]);
                chars.method("map", vec![copies]).method(all, vec![])
            }

            (Type::Bytes, _) => {
                let numbers = Expr::name("|one| i64::from(*one)");
                held.method("iter", vec![]).method("map", vec![numbers]).method(all, vec![])
            }
            _ => return None,
        })
    }

    /// Brings a list into order. The keys are there already, so that nothing of the program runs meanwhile.
    pub fn order(&mut self, args: &[Slot], by_keys: bool, has_reverse: bool) -> StmtKind {
        let list = Expr::Name(self.name(args[0])).method("borrow_mut", vec![]);
        let of = if by_keys { args[1] } else { args[0] };
        let Type::List(item) = self.body.slots[of].ty.clone() else {
            return StmtKind::Value(no_rust("this order"));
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
        let list = Expr::BorrowMut(Box::new(list));
        StmtKind::Value(self.low.help(Helper::SortByKeys, vec![list, keys, order]))
    }
}
