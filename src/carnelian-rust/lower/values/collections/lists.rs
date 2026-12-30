//! Lists that are written out, and parts of a list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind, Why};
use crate::lower::types::owned;
use crate::lower::values::collections::comprehensions::{in_a_block, new};
use crate::lower::values::Rep;
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::builtins::Method;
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

    /// Joins two lists, using the first one again when nothing else needs it.
    pub fn join_lists(&mut self, left: &program::Expr, right: &program::Expr, span: Span) -> Expr {
        let (first, second) = (self.value(left), self.value(right));
        let own = |rep, part: &program::Expr| {
            rep == Rep::New || (rep == Rep::Place && self.plan.is_last(part))
        };
        let (take_first, take_second) = (own(first.rep, left), own(second.rep, right));

        for (part, taken) in [(left, take_first), (right, take_second)] {
            if !taken && !matches!(part.kind, ExprKind::Bytes(_)) {
                self.note_because(part, Why::Together);
            }
        }
        if !take_first && !take_second {
            return self.help(Helper::Join, vec![first.read(), second.read()]);
        }

        let out = self.plan.free("joined");
        let begin = if take_first { first.expr } else { first.expr.method("to_vec", vec![]) };
        let (method, more) = match take_second || matches!(right.kind, ExprKind::Bytes(_)) {
            true => ("extend", second.expr),
            false => ("extend_from_slice", second.read()),
        };
        let extend = StmtKind::Value(Expr::name(&out).method(method, vec![more]));
        in_a_block(vec![new(&out, begin), extend], Expr::Name(out), span)
    }

    /// `of[at]`, which is `value`: a reference to the item, or a small item itself.
    pub fn index(
        &mut self,
        of: &program::Expr,
        at: &program::Expr,
        value: &program::Expr,
    ) -> (Expr, Rep) {
        if let ExprKind::Method { method: Method::Chars, of: text, .. } = &of.kind {
            if text.ty == Type::Str {
                let args = vec![self.read(text), self.plain(at), self.line(value.span)];
                return (self.help(Helper::CharAt, args), Rep::Slice);
            }
        }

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
                return first;
            }
        }

        let args = vec![self.read(of), self.plain(at), self.line(value.span)];
        let item = self.help(Helper::Item, args);

        match value.ty.is_plain() || self.holds_references(of) {
            true => (Expr::Deref(Box::new(item)), Rep::Ref),
            false => (item, Rep::Ref),
        }
    }

    /// `of[from:to]` or `of[from:to:step]`.
    pub fn slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        span: Span,
    ) -> (Expr, Rep) {
        if let Some(step) = step {
            let of_expr = self.read(of);
            let (from, to) = (self.opt_plain(from), self.opt_plain(to));
            let step = self.plain(step);
            let line = self.line(span);
            let helper = if of.ty == Type::Str { Helper::TextSliceStep } else { Helper::SliceStep };
            return (self.help(helper, vec![of_expr, from, to, step, line]), Rep::New);
        }

        if let ExprKind::Method { method: Method::Chars, of: text, .. } = &of.kind {
            if text.ty == Type::Str {
                let text = self.read(text);
                let (from, to) = self.ends(from, to);
                let cut = self.help(Helper::TextSlice, vec![text, from, to]);
                let chars =
                    cut.method("chars", vec![]).method("map", vec![Expr::name("String::from")]);
                return (chars.method("collect::<Vec<String>>", vec![]), Rep::New);
            }
        }

        let helper = if of.ty == Type::Str { Helper::TextSlice } else { Helper::Slice };
        let of = self.read(of);
        let (from, to) = self.ends(from, to);
        (self.help(helper, vec![of, from, to]), Rep::Slice)
    }

    /// An optional integer expression as `Some(n)` or `None`.
    pub fn opt_plain(&mut self, value: Option<&program::Expr>) -> Expr {
        match value {
            Some(one) => Expr::call("Some", self.plain(one)),
            None => Expr::name("None"),
        }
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
