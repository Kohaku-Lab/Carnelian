//! Expressions whose result the statement discards.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::program::{Expr, ExprKind, StmtKind};
use crate::source::Span;
use crate::syntax::tree::{self, Comparison, ExprKind as Written};
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// The one expression whose success has no binding, including a handled await.
    pub(super) fn direct_call(written: &tree::Expr) -> Span {
        let source = match &written.kind {
            Written::Rescue { value, how: tree::Rescue::Stop } => value.as_ref(),
            _ => written,
        };
        let call = match &source.kind {
            Written::Await(inner) => inner.as_ref(),
            _ => source,
        };
        call.span
    }

    /// A deliberate discard has no binding that could keep the result alive.
    pub(super) fn discard(&self, value: Expr) -> StmtKind {
        StmtKind::Value(value)
    }

    /// A statement can discard a result if evaluating it has an effect of its own.
    pub(super) fn expression_statement(&mut self, written: &tree::Expr) -> Vec<StmtKind> {
        if matches!(written.kind, Written::None) {
            self.wrong_type(
                written.span,
                "`None` does nothing here".into(),
                "leave this block empty",
                "pass".into(),
            );
            return Vec::new();
        }

        let before = self.found.len();
        let outer = self.discarded.replace(Self::direct_call(written));
        let around = self.alone.replace(written.span);
        let checked = self.value(written);
        (self.discarded, self.alone) = (outer, around);

        if self.found.len() == before && !matches!(checked.ty, Type::None | Type::Broken) {
            if checked.does_something() {
                self.use_result(&checked, written);
            } else {
                self.found.push(self.unused(&checked, written));
            }
        }

        let after = self.never_comes_back(&checked).then_some(StmtKind::Exited);
        [StmtKind::Value(checked)].into_iter().chain(after).collect()
    }

    /// Show the most likely change first, then the explicit way to discard a result.
    fn unused(&self, value: &Expr, written: &tree::Expr) -> Diagnostic {
        let source = write_value(written);
        let mut wrong =
            Diagnostic::new(Kind::Type, written.span, "this line does nothing with the result");
        if let Some((meaning, replacement)) = repair(value, written, &source) {
            wrong = wrong.or(meaning, replacement);
        } else {
            let mut name = "one".to_owned();
            while self.names.contains_key(&name) || self.is_const(&name) {
                name.push('_');
            }
            wrong = wrong.or("keep the result", format!("{name} = {source}"));
        }

        wrong.or("or drop it on purpose", format!("_ = {source}")).edit(self.dropped(written.span))
    }

    /// The edit that drops a result, which takes the place of the `_` that somebody may read.
    pub fn dropped(&self, written: Span) -> Edit {
        let start = Span::new(written.start, written.start);
        let is_read = self.mentions.iter().any(|one| one.name == "_");
        Edit { changes: vec![(start, "_ = ".to_owned())], keeps: !is_read }
    }
}

/// Distinguish a new list, a new string and a test for equality from an in-place change.
fn repair(value: &Expr, written: &tree::Expr, source: &str) -> Option<(&'static str, String)> {
    match (&value.kind, &written.kind) {
        (ExprKind::Sorted(sort), Written::Call { args, .. }) if sort.list.is_place() => {
            let (first, options) = args.split_first()?;
            let name = first.value.name()?;
            let mut args = Vec::new();
            for arg in options {
                args.push(format!("{}={}", arg.name.as_ref()?.text, write_value(&arg.value)));
            }
            Some(("sort the list in place", format!("{name}.sort({})", args.join(", "))))
        }

        (ExprKind::Method { of, .. }, Written::Call { callee, .. })
            if matches!(of.kind, ExprKind::Local(_))
                && of.ty == Type::Str
                && value.ty == Type::Str =>
        {
            let Written::Attribute { of, .. } = &callee.kind else { return None };
            Some(("keep the new text", format!("{} = {source}", of.name()?)))
        }

        (ExprKind::Compare { left, right, .. }, Written::Compare { first, rest })
            if matches!(left.kind, ExprKind::Local(_)) && left.ty.takes(&right.ty) =>
        {
            let [(Comparison::Equal, right)] = rest.as_slice() else { return None };
            Some(("assign the value", format!("{} = {}", first.name()?, write_value(right))))
        }
        _ => None,
    }
}
