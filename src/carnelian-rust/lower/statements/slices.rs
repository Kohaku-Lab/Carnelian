//! Entries and slices that are taken out, and slices that get other items.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::program::{self, ExprKind};
use crate::source::Span;

impl Lowerer<'_> {
    /// `del place`, where the place is an entry of a dict or a slice of a list.
    pub fn delete(&mut self, place: &program::Expr) -> Vec<StmtKind> {
        if let ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.delete_slice(
                of,
                from.as_deref(),
                to.as_deref(),
                step.as_deref(),
                place.span,
            );
        }

        let ExprKind::Entry { of, key } = &place.kind else {
            unreachable!("only an entry of a dict or a slice of a list is deleted");
        };

        let removed = self.removed(of, key, place.span);
        vec![StmtKind::Value(removed)]
    }

    /// `of[from:to:step] = value`.
    pub(super) fn put_slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        value: &program::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let (lines, mut bounds, values) = self.slice_args(of, from, to, step, Some(value));
        let target = self.lend(of);
        bounds.insert(0, target);
        bounds.push(values.expect("slice assignment has values"));
        bounds.push(self.line(span));

        let call = StmtKind::Value(self.help(Helper::SliceSet, bounds));
        lines.into_iter().map(|line| line.kind).chain([call]).collect()
    }

    /// `del of[from:to:step]`.
    fn delete_slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        span: Span,
    ) -> Vec<StmtKind> {
        let (lines, mut bounds, _) = self.slice_args(of, from, to, step, None);
        let target = self.lend(of);
        bounds.insert(0, target);
        bounds.push(self.line(span));

        let call = StmtKind::Value(self.help(Helper::SliceDel, bounds));
        lines.into_iter().map(|line| line.kind).chain([call]).collect()
    }

    /// Evaluates slice bounds (and optional replacement list) safely before mutably borrowing `of`.
    fn slice_args(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        value: Option<&program::Expr>,
    ) -> (Vec<Stmt>, Vec<Expr>, Option<Expr>) {
        let mut used = Vec::new();
        let mut given = Vec::new();
        for expr in [from, to, step].into_iter().flatten() {
            used.push(expr);
            given.push(self.plain(expr));
        }
        if let Some(val) = value {
            used.push(val);
            given.push(self.owned(val));
        }

        let (lines, taken) = self.before(of, &used, given, false);
        let mut iter = taken.into_iter();
        let opt = |bound: Option<&program::Expr>, iter: &mut std::vec::IntoIter<Expr>| match bound {
            Some(_) => Expr::call("Some", iter.next().expect("bound matches")),
            None => Expr::name("None"),
        };
        let bounds = vec![opt(from, &mut iter), opt(to, &mut iter), opt(step, &mut iter)];
        (lines, bounds, value.map(|_| iter.next().expect("value matches")))
    }

    /// The value of an entry that is taken out of a dict.
    pub fn removed(&mut self, of: &program::Expr, key: &program::Expr, span: Span) -> Expr {
        let key = self.key(key);
        let of = self.lend(of);
        let line = self.line(span);
        self.help(Helper::Remove, vec![of, key, line])
    }
}
