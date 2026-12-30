//! Dicts and sets.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::collections::comprehensions::{in_a_block, new};
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// `{key: value}`, a dict of type `ty`.
    pub fn entries(&mut self, entries: &[(program::Expr, program::Expr)], ty: &Type) -> Expr {
        if let (Type::Dict(key, value), true) = (ty, entries.is_empty()) {
            return Expr::NoEntriesOf(format!("{}, {}", owned(key), owned(value)));
        }

        // Rust learns nothing from a `None` alone.
        let is_none = |value: &program::Expr| matches!(value.kind, ExprKind::Nothing);
        if let (Type::Dict(_, ty), true) = (ty, entries.iter().all(|(_, value)| is_none(value))) {
            let entries = entries.iter().map(|(key, _)| (self.owned(key), self.typed_none(ty)));
            return Expr::Entries(entries.collect());
        }

        let entries = entries.iter().map(|(key, value)| (self.owned(key), self.owned(value)));
        Expr::Entries(entries.collect())
    }

    /// A value for Rust itself, copying the contents rather than the pointer if shared.
    pub fn contents(&mut self, value: &program::Expr) -> Expr {
        if matches!(value.kind, ExprKind::Local(var) if self.plan.shared.contains(&var)) {
            self.plain(value).method("clone", vec![])
        } else {
            self.owned(value)
        }
    }

    /// A pair of values for a Rust operator.
    pub fn operands(&mut self, left: &program::Expr, right: &program::Expr) -> (Expr, Expr) {
        (self.contents(left), self.contents(right))
    }

    /// A Rust parameter or enum field with its own elements.
    pub fn for_crate(&mut self, value: &program::Expr) -> Expr {
        if !crate::program::by_steps() {
            return self.owned(value);
        }
        if let Type::List(item) = &value.ty {
            if crate::lower::stepped::is_shared(item) {
                let inner = Expr::name("one").method("borrow", vec![]).method("clone", vec![]);
                let each = Expr::Closure { params: vec!["one".into()], value: Box::new(inner) };
                let items = self.plain(value).method("iter", vec![]);
                return items.method("map", vec![each]).method("collect", vec![]);
            }
        }
        self.contents(value)
    }

    /// Adds entries and collections to a fresh list or dict in their written order.
    pub fn spread(&mut self, parts: &[program::Expr], ty: &Type, span: Span) -> Expr {
        let name = self.plan.free("out");
        let initial = match ty {
            Type::List(_) => self.items(&[], ty),
            _ => self.entries(&[], ty),
        };
        let mut lines = vec![new(&name, initial)];
        let add = |method, args| StmtKind::Value(Expr::name(&name).method(method, args));

        for part in parts {
            match &part.kind {
                ExprKind::List(items) => {
                    for item in items {
                        lines.push(add("push", vec![self.owned(item)]));
                    }
                }

                ExprKind::Dict(entries) => {
                    for (key, item) in entries {
                        lines.push(add("insert", vec![self.owned(key), self.owned(item)]));
                    }
                }
                _ => lines.push(add("extend", vec![self.owned(part)])),
            }
        }

        in_a_block(lines, Expr::Name(name), span)
    }

    /// Combines named arguments whose keys are known only when the program runs.
    pub fn options(&mut self, parts: &[program::Expr], reserved: &[String], span: Span) -> Expr {
        let maps = Expr::Array(parts.iter().map(|part| self.contents(part)).collect());
        let fixed = Expr::Array(reserved.iter().cloned().map(Expr::Text).collect()).borrow();
        let args = vec![maps, fixed, self.line(span)];
        self.help(Helper::Options, args)
    }

    /// `{a, b}`, a set of type `ty`.
    pub fn members(&mut self, items: &[program::Expr], ty: &Type) -> Expr {
        match ty {
            Type::Set(item) if items.is_empty() => Expr::NoMembersOf(owned(item)),
            _ => Expr::Members(items.iter().map(|one| self.owned(one)).collect()),
        }
    }
}
