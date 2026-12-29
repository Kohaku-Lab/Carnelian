//! Dicts and sets.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::types::owned;
use crate::program::{self, ExprKind};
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

    /// `{a, b}`, a set of type `ty`.
    pub fn members(&mut self, items: &[program::Expr], ty: &Type) -> Expr {
        match ty {
            Type::Set(item) if items.is_empty() => Expr::NoMembersOf(owned(item)),
            _ => Expr::Members(items.iter().map(|one| self.owned(one)).collect()),
        }
    }
}
