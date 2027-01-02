//! Type-directed truth tests, hash codes and ordering.

use crate::form::rust::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::form::words::shown::{reference, Words};
use crate::program::Comparison;
use crate::types::{Size, Type};

impl Words<'_> {
    /// `__bool__` and `__len__` are already calls in the steps.
    pub fn truth(&mut self, ty: &Type, value: Expr) -> Expr {
        let Type::Maybe(inner) = ty else { return truth(ty, value) };
        if matches!(
            inner.as_ref(),
            Type::Class(..) | Type::Enum(_) | Type::Rust(_) | Type::Tuple(_) | Type::Distinct(..)
        ) {
            return value.method("is_some", vec![]);
        }

        let item = Expr::name("one");
        let read = match inner.as_ref() {
            Type::List(_) | Type::Set(_) | Type::Dict(..) => item.method("borrow", vec![]),
            ty if ty.is_plain() => item.deref(),
            _ => item,
        };
        let test = truth(inner, read);
        if matches!(test, Expr::Bool(true)) {
            return value.method("is_some", vec![]);
        }

        let yes = Expr::Closure { params: vec!["one".into()], value: Box::new(test) };
        value.method("as_ref", vec![]).method("is_some_and", vec![yes])
    }

    /// A hash method has already given a number. Only the reserved value needs changing.
    pub fn hash_own(&mut self, number: Expr) -> Expr {
        self.help(Helper::HashOwn, vec![number])
    }

    /// `hash` takes an exact slice or a reference to the value, including each tuple part.
    pub fn hash(&mut self, ty: &Type, value: Expr) -> Expr {
        match ty {
            Type::BigInt => Expr::call("carnelian_std::bigint::hash", value),
            Type::Tuple(parts) => self.hash_parts(parts, value),
            Type::Distinct(_, base) => {
                let field = Expr::Field { of: Box::new(value), name: "0".into() };
                self.hash(base, if base.is_plain() { field } else { field.borrow() })
            }
            Type::Str | Type::Bytes => {
                let ty = if *ty == Type::Str { "str" } else { "[u8]" };
                self.need(Helper::Hash);
                Expr::HelpAs { helper: Helper::Hash, ty: ty.into(), args: vec![value] }
            }

            Type::Class(..) | Type::Enum(_) => self.hash_own(value.method("hashed", vec![])),
            Type::Sized(Size::U64) => self.help(Helper::Hash, vec![value.borrow()]),
            Type::Sized(Size::Usize) => self.help(Helper::Hash, vec![value.cast("u64").borrow()]),
            Type::Sized(_) => self.help(Helper::Hash, vec![value.cast("i64").borrow()]),
            _ => self.help(Helper::Hash, vec![reference(ty, value)]),
        }
    }

    /// Hashes a tuple without evaluating its source more than once.
    fn hash_parts(&mut self, parts: &[Type], value: Expr) -> Expr {
        let kind =
            StmtKind::Let { mutable: false, name: "__tuple".into(), ty: None, value: Some(value) };
        let hashes = parts
            .iter()
            .enumerate()
            .map(|(at, ty)| {
                let part =
                    Expr::Field { of: Box::new(Expr::name("__tuple")), name: at.to_string() };
                self.hash(ty, if ty.is_plain() { part } else { part.borrow() })
            })
            .collect();

        let value = self.help(Helper::HashAll, vec![Expr::Array(hashes).borrow()]);
        let body = vec![Stmt { kind, span: Default::default() }];
        Expr::block(body, value)
    }

    /// A comparator for references to the elements, with the operation's line on an unordered pair.
    pub fn order(&mut self, item: &Type) -> Expr {
        if super::asks(item) {
            return super::ordering::ordered(item, false);
        }

        let partial = item.has(&|ty| {
            matches!(ty, Type::Float | Type::Sized(Size::F32 | Size::F64))
                || matches!(ty, Type::Distinct(_, base) if !base.is_key())
        });

        if !partial {
            return Expr::name("std::cmp::Ord::cmp");
        }

        let [a, b] = ["a", "b"].map(Expr::name);
        let value = self.compare_items(item, a, b);
        Expr::Closure { params: vec!["a".into(), "b".into()], value: Box::new(value) }
    }

    /// The first greatest item is the first least item under the opposite comparison.
    pub fn reverse_order(&mut self, item: &Type) -> Expr {
        if super::asks(item) {
            return super::ordering::ordered(item, true);
        }
        let value = self.compare_items(item, Expr::name("b"), Expr::name("a"));
        Expr::Closure { params: vec!["a".into(), "b".into()], value: Box::new(value) }
    }

    /// The order of two already evaluated references, in the direction asked for.
    pub fn compare_items(&mut self, item: &Type, a: Expr, b: Expr) -> Expr {
        let line = self.line.clone();
        match item {
            Type::Float => self.help(Helper::Order, vec![a.deref(), b.deref(), line]),
            _ => self.help(Helper::OrderAny, vec![a, b, line]),
        }
    }
}

/// A non-optional value in a condition.
fn truth(ty: &Type, value: Expr) -> Expr {
    let differs = Sign::Comparison(Comparison::Differs);
    match ty.held() {
        Type::Bool => value,
        Type::None => Expr::Bool(false),
        Type::Float | Type::Sized(Size::F32 | Size::F64) => {
            Expr::binary(value, differs, Expr::Float(0.0))
        }
        Type::Int | Type::Sized(_) => Expr::binary(value, differs, Expr::Int(0)),
        Type::BigInt => Expr::binary(value.method("bits", vec![]), differs, Expr::Int(0)),

        Type::Tuple(items) => Expr::Bool(!items.is_empty()),
        Type::Str | Type::Bytes | Type::List(_) | Type::Set(_) | Type::Dict(..) => {
            value.receiver().method("is_empty", vec![]).turned()
        }
        _ => Expr::Bool(true),
    }
}
