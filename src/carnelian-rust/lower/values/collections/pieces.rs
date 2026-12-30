//! Pieces of a text, where nobody needs texts of their own.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::statements::apart;
use crate::lower::values::collections::lists::is_owned_temp;
use crate::lower::values::{text, Lowered, Rep};
use crate::program::{self, ExprKind, Sort, Source};
use crate::source::Span;
use crate::types::builtins::Method;

impl Lowerer<'_> {
    /// The pieces of a text, for `text.split(...)`.
    pub fn pieces(&mut self, value: &program::Expr) -> Option<Expr> {
        let ExprKind::Method { method: Method::Split, of, args, .. } = &value.kind else {
            return None;
        };
        if of.ty != crate::types::Type::Str || args.len() > 1 {
            return None;
        }

        let between = match args.as_slice() {
            [] => None,
            [arg] => match &arg.kind {
                ExprKind::Some(inner) => Some(&**inner),
                _ if arg.ty == crate::types::Type::Str => Some(arg),
                _ => return None,
            },
            _ => return None,
        };

        let of = self.read(of);
        let Some(between) = between else {
            return Some(self.help(Helper::Words, vec![of]));
        };

        let between = text(self.value(between));
        let line = self.line(value.span);
        Some(self.help(Helper::Cut, vec![of, between, line]))
    }

    /// The same as something to look at, or the list with such pieces that has a name.
    pub fn lent_pieces(&mut self, list: &program::Expr) -> Option<Expr> {
        match self.holds_pieces(list) {
            true => Some(self.read(list)),
            false => self.pieces(list).map(Expr::borrow),
        }
    }

    /// Whether the items of a list with a name are pieces of a text.
    pub fn holds_pieces(&self, list: &program::Expr) -> bool {
        match &list.kind {
            ExprKind::Local(var) => self.plan.holds_pieces(*var),
            ExprKind::Slice { of, .. } => self.holds_pieces(of),
            _ => false,
        }
    }

    /// Reference to `value` for `crn::repr`, sorting by reference when `value` is `sorted(...)`.
    pub fn shown_item(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::Sorted(sort) = &value.kind {
            if let Some(refs) = self.sorted_refs(sort, value.span, false) {
                return refs.borrow();
            }
        }
        if value.ty.is_plain() {
            self.plain(value).borrow()
        } else {
            self.read(value)
        }
    }

    /// Sorts references (`Vec<&T>`, or `Vec<&str>` when `as_str`) without cloning elements.
    pub fn sorted_refs(&mut self, sort: &Sort, span: Span, as_str: bool) -> Option<Expr> {
        if sort.ty.is_plain() {
            return None;
        }
        let collected = self.sorted_ref_items(&sort.list, as_str)?;
        let name = self.plan.fresh("own");
        let kind =
            StmtKind::Let { mutable: true, name: name.clone(), ty: None, value: Some(collected) };

        let own = Lowered::new(Expr::name(&name), Rep::Place);
        let sorted = self.in_order(sort, own, true, span);
        let mut lines = vec![kind];
        let (more, last) = apart(sorted);
        lines.extend(more);
        lines.push(StmtKind::Value(last));

        let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        Some(Expr::Block { body, value: Box::new(Expr::Name(name)) })
    }

    /// Collects `&T` (or `&str`) references from a staying source of `sorted(...)`.
    fn sorted_ref_items(&mut self, list: &program::Expr, as_str: bool) -> Option<Expr> {
        let stays = |of: &program::Expr| {
            of.root().is_some()
                || matches!(of.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. })
        };
        let finish = |iter: Expr| {
            let iter =
                if as_str { iter.method("map", vec![Expr::name("String::as_str")]) } else { iter };
            iter.method("collect::<Vec<_>>", vec![])
        };

        if let Some(source) = self.identity_source(list) {
            let found = match source {
                Source::Set(of) | Source::List(of) if stays(of) && !self.holds_references(of) => {
                    Some((of, "iter"))
                }
                Source::Keys(of) if stays(of) => Some((of, "keys")),
                Source::Values(of) if stays(of) => Some((of, "values")),
                _ => None,
            };

            let (of, method) = found?;
            return Some(finish(self.plain(of).method(method, vec![])));
        }

        if stays(list) && !self.holds_references(list) {
            return Some(finish(self.plain(list).method("iter", vec![])));
        }
        None
    }

    /// The source of `[x for x in source]` when it is a plain unfiltered identity comprehension.
    fn identity_source<'a>(&self, list: &'a program::Expr) -> Option<&'a Source> {
        let ExprKind::Comprehension(made) = &list.kind else {
            return None;
        };
        let is_id = made.each.next.is_none()
            && made.each.conditions.is_empty()
            && matches!(made.element.kind, ExprKind::Local(item) if made.each.items == [item] && !self.plan.changes(item));
        is_id.then_some(&made.each.source)
    }

    /// Owned `Vec<T>` source for `sorted(...)`, moving elements out of temporary or dead sources.
    pub(super) fn owned_sort_source(&mut self, sort: &Sort) -> Expr {
        if let Some(source) = self.identity_source(&sort.list) {
            let can_move = |of: &program::Expr| {
                is_owned_temp(of)
                    || (matches!(of.kind, ExprKind::Local(v) if self.reps[v] == Rep::Place)
                        && !self.holds_references(of)
                        && self.plan.is_last(of)
                        && !self.is_drop_field(of))
            };

            let method = match source {
                Source::List(of) if can_move(of) => return self.plain(of),
                Source::Set(of) if can_move(of) => Some((of, "into_iter")),
                Source::Keys(of) if can_move(of) => Some((of, "into_keys")),
                Source::Values(of) if can_move(of) => Some((of, "into_values")),
                _ => None,
            };
            if let Some((of, method)) = method {
                return self.plain(of).method(method, vec![]).method("collect::<Vec<_>>", vec![]);
            }
        }
        self.owned(&sort.list)
    }
}
