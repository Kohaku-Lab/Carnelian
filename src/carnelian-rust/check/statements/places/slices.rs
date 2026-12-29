//! Slice assignment and deletion on lists.

use crate::check::checker::Checker;
use crate::check::sharing::Change;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// `of[from:to:step] = value`.
    pub(super) fn put_slice(
        &mut self,
        of: &tree::Expr,
        from: &Option<Box<tree::Expr>>,
        to: &Option<Box<tree::Expr>>,
        step: &Option<Box<tree::Expr>>,
        value: &tree::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let written = write_value(of);
        let list = self.value(of);
        let from = from.as_ref().map(|one| Box::new(self.place(one)));
        let to = to.as_ref().map(|one| Box::new(self.place(one)));
        let step = step.as_ref().map(|one| Box::new(self.place(one)));

        if matches!(list.ty, Type::Str | Type::Bytes) {
            let message = match list.ty {
                Type::Str => "a str never changes; make a new one",
                _ => "bytes never change; make new ones",
            };
            self.wrong(Kind::Type, span, message);
            self.value(value);
            return vec![];
        }

        let item = self.need_list(&list, "a slice is replaced in");
        let list_ty = Type::List(Box::new(item));
        let given = self.expected(value, &list_ty, |other| {
            format!("`{written}` holds {list_ty}, and this is {other}")
        });
        if list.ty != Type::Broken && self.need_place(&list) {
            self.change(&list, Change::Itself, &written, list.span);
            self.store_items(&list, &given);
        }

        let slice = Expr {
            kind: ExprKind::Slice { of: Box::new(list), from, to, step },
            ty: list_ty,
            span,
        };
        vec![StmtKind::Put { place: slice, value: given }]
    }

    /// `del of[from:to:step]`.
    pub(super) fn delete_slice(
        &mut self,
        of: &Expr,
        target: Expr,
        place: &tree::Expr,
    ) -> Vec<StmtKind> {
        if !matches!(of.ty, Type::List(_)) {
            if of.ty != Type::Broken {
                let message = match of.ty {
                    Type::Str => "a str never changes; make a new one",
                    Type::Bytes => "bytes never change; make new ones",
                    _ => "only a slice of a list can be deleted",
                };
                self.wrong(Kind::Type, place.span, message);
            }
            return vec![];
        }

        let written = match &place.kind {
            tree::ExprKind::Slice { of, .. } => write_value(of),
            _ => write_value(place),
        };
        if self.need_place(of) {
            self.change(of, Change::Itself, &written, place.span);
        }
        vec![StmtKind::Delete(target)]
    }
}
