//! Lists that are written out, and parts of a list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::types::owned;
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// `[a, b]`, a list of type `ty`.
    pub fn items(&mut self, items: &[program::Expr], ty: &Type) -> Expr {
        match ty {
            Type::List(item) if items.is_empty() => Expr::NoItemsOf(owned(item)),
            _ => Expr::Items(items.iter().map(|one| self.owned(one)).collect()),
        }
    }

    /// `of[at]`, which is `value`: a reference to the item, or a small item itself.
    pub fn index(&mut self, of: &program::Expr, at: &program::Expr, value: &program::Expr) -> Expr {
        let args = vec![self.read(of), self.plain(at), self.line(value.span)];
        let item = self.help(Helper::Item, args);

        match value.ty.is_plain() || self.holds_references(of) {
            true => Expr::Deref(Box::new(item)),
            false => item,
        }
    }

    /// `of[from:to]`.
    pub fn slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
    ) -> Expr {
        let of = self.read(of);
        let from = from.map_or(Expr::Int(0), |one| self.plain(one));
        let to = to.map_or(Expr::Name("i64::MAX".to_owned()), |one| self.plain(one));

        self.help(Helper::Slice, vec![of, from, to])
    }

    /// `len(of)`.
    pub fn len(&mut self, of: &program::Expr) -> Expr {
        let list = self.plain(of);

        let count = match of.ty {
            Type::Str => list.method("chars", vec![]).method("count", vec![]),
            _ => list.method("len", vec![]),
        };
        Expr::Cast { value: Box::new(count), ty: "i64" }
    }

    /// Whether the items of a list are references.
    pub fn holds_references(&self, list: &program::Expr) -> bool {
        match &list.kind {
            ExprKind::Local(name) => self.locals[name].is_view,
            ExprKind::Slice { of, .. } => self.holds_references(of),
            _ => false,
        }
    }
}
