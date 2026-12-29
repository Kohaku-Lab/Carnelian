//! Lists that are written out, and parts of a list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// `[a, b]`, a list of type `ty`.
    pub fn items(&mut self, items: &[program::Expr], ty: &Type) -> Expr {
        match ty {
            Type::List(item) if items.is_empty() => Expr::NoItemsOf(owned(item)),
            Type::List(item) if items.iter().all(|one| matches!(one.kind, ExprKind::Nothing)) => {
                Expr::Items(items.iter().map(|_| self.typed_none(item)).collect())
            }
            _ => Expr::Items(items.iter().map(|one| self.owned(one)).collect()),
        }
    }

    /// `of[at]`, which is `value`: a reference to the item, or a small item itself.
    pub fn index(
        &mut self,
        of: &program::Expr,
        at: &program::Expr,
        value: &program::Expr,
    ) -> (Expr, Rep) {
        if let Some(pieces) = self.lent_pieces(of) {
            let args = vec![pieces, self.plain(at), self.line(value.span)];
            return (self.help(Helper::Piece, args), Rep::Slice);
        }

        if let Some((list, is_slice)) = self.lent_list(of) {
            let args = vec![list.borrow(), self.plain(at), self.line(value.span)];
            let item = self.help(Helper::Item, args);
            let made = self.lent_item(item, &value.ty, is_slice);
            return (made.expr, made.rep);
        }

        if let (ExprKind::Sorted(sort), ExprKind::Int(0)) = (&of.kind, &at.kind) {
            if let Some(first) = self.first_of(sort, value.span) {
                return (if value.ty.is_plain() { first.deref() } else { first }, Rep::Ref);
            }
        }

        let args = vec![self.read(of), self.plain(at), self.line(value.span)];
        let item = self.help(Helper::Item, args);

        match value.ty.is_plain() || self.holds_references(of) {
            true => (Expr::Deref(Box::new(item)), Rep::Ref),
            false => (item, Rep::Ref),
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
        let (from, to) = self.ends(from, to);
        self.help(Helper::Slice, vec![of, from, to])
    }

    /// The numbers where a stretch begins and ends.
    pub fn ends(
        &mut self,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
    ) -> (Expr, Expr) {
        let from = from.map_or(Expr::Int(0), |one| self.plain(one));
        let to = to.map_or(Expr::name("i64::MAX"), |one| self.plain(one));
        (from, to)
    }

    /// Whether the items of a list are references.
    pub fn holds_references(&self, list: &program::Expr) -> bool {
        match &list.kind {
            ExprKind::Local(var) => self.plan.is_view(*var),
            ExprKind::Slice { of, .. } => self.holds_references(of),
            _ => false,
        }
    }
}
