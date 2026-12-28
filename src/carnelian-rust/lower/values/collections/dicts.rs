//! Dicts.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::types::owned;
use crate::program;
use crate::types::Type;

impl Lowerer<'_> {
    /// `{key: value}`, a dict of type `ty`.
    pub fn entries(&mut self, entries: &[(program::Expr, program::Expr)], ty: &Type) -> Expr {
        if let (Type::Dict(key, value), true) = (ty, entries.is_empty()) {
            return Expr::NoEntriesOf(format!("{}, {}", owned(key), owned(value)));
        }

        let entries = entries.iter().map(|(key, value)| (self.owned(key), self.owned(value)));
        Expr::Entries(entries.collect())
    }
}
