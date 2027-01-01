//! `is` asks for the same object, not for equal contents. Absence is a property of an optional value.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Comparison, Expr, ExprKind};
use crate::source::Span;
use crate::types::{short, Type};

impl Checker {
    /// Chooses between testing for absence and comparing two identities.
    pub(super) fn identity(
        &mut self,
        op: Comparison,
        left: Expr,
        right: Expr,
        span: Span,
    ) -> ExprKind {
        let not = op == Comparison::IsNot;
        if matches!(right.kind, ExprKind::Nothing) {
            return self.is_none(left, not).0;
        }
        if matches!(left.kind, ExprKind::Nothing) {
            return self.is_none(right, not).0;
        }

        let (a, b) = (left.ty.present_type(), right.ty.present_type());
        for (one, ty) in [(&left, a), (&right, b)] {
            if !has_identity(ty) {
                return self.no_identity(ty, op, &left, &right, span);
            }
            if self.only_content(one) {
                let message = "a `view` borrows the contents, not the identity".to_owned();
                self.wrong_type(
                    one.span,
                    message,
                    "take the object",
                    "leave out `view`".to_owned(),
                );
                return ExprKind::Broken;
            }
        }

        if a != b && !self.is_below(a, b) && !self.is_below(b, a) {
            let message = format!("{a} and {b} cannot be the same object");
            self.wrong(Kind::Type, span, message);
            return ExprKind::Broken;
        }
        ExprKind::Compare { op, left: Box::new(left), right: Box::new(right) }
    }

    /// A borrowed parameter has no identity. A shared item reached through it brings its own.
    pub fn only_content(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Known(inner) | ExprKind::Some(inner) | ExprKind::AsAny(inner) => {
                self.only_content(inner)
            }
            ExprKind::Local(n) => self.vars[*n].is_view || self.vars[*n].content_only,
            ExprKind::Choice { yes, no, .. } => self.only_content(yes) || self.only_content(no),
            ExprKind::Field { of, name } => {
                let field = self.field_type(&of.ty, name);
                field.is_some_and(|ty| matches!(ty.bare(), Type::Own(_))) && self.only_content(of)
            }

            ExprKind::Index { of, .. } | ExprKind::Entry { of, .. } => self.borrowed_item(of),
            _ => false,
        }
    }

    /// A part with no handle of its own borrows its identity from the whole.
    pub fn borrowed_item(&self, of: &Expr) -> bool {
        let held = match of.ty.bare() {
            Type::List(item) | Type::Dict(_, item) => matches!(**item, Type::Own(_)),
            _ => false,
        };
        held && self.only_content(of)
    }

    /// Explains why this type cannot promise an identity. Only a test of a bool literal is a direct truth test.
    fn no_identity(
        &mut self,
        ty: &Type,
        op: Comparison,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> ExprKind {
        let sign = if op == Comparison::IsNot { "!=" } else { "==" };
        let message = format!("{ty} has no identity");
        let wrong = Diagnostic::new(Kind::Type, span, message);

        let wrong = match ty {
            Type::Param(_) => {
                let message = format!("{ty} could be a number or text, which have no identity");
                Diagnostic::new(Kind::Type, span, message)
            }
            Type::Rust(one) => self.foreign_identity(one, span),
            Type::Function(_) => {
                wrong.or("compare a name or an identifier instead", "a_name == b_name")
            }

            Type::Class(name, _) if name.is_error => {
                wrong.or("ask for the kind or compare the fields", "isinstance(error, Kind)")
            }
            Type::Bool if left.ty == Type::Bool && right.ty == Type::Bool => {
                self.bool_identity(wrong, op, left, right, span)
            }

            _ => {
                let wrong = wrong.or("compare the values", sign);
                let gap = left.span.end..right.span.start;
                let between = self.own_source.text.get(gap).unwrap_or_default();
                let start = left.span.end + between.len() - between.trim_start().len();
                if between.trim() == op.mark() {
                    wrong.other(Span { start, end: start + op.mark().len() }, sign)
                } else {
                    wrong
                }
            }
        };

        self.found.push(wrong);
        ExprKind::Broken
    }

    /// A crate decides what identity means for its own types.
    fn foreign_identity(&self, one: &crate::types::Foreign, span: Span) -> Diagnostic {
        let name = short(&one.path);
        let message = format!(
            "Carnelian does not know whether {name} has an identity; use the crate's own method"
        );
        let wrong = Diagnostic::new(Kind::Type, span, message);
        if self.has_rust_method(one, "ptr_eq") {
            wrong.or("compare the pointers", format!("{name}.ptr_eq(a, b)"))
        } else {
            wrong
        }
    }

    /// Replacing `flag is True` with `flag` preserves the result when the type is bool.
    fn bool_identity(
        &self,
        wrong: Diagnostic,
        op: Comparison,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> Diagnostic {
        let not = op == Comparison::IsNot;
        let (value, truth) = match (&left.kind, &right.kind) {
            (_, ExprKind::Bool(t)) => (left, *t),
            (ExprKind::Bool(t), _) => (right, *t),
            _ => return wrong.or("compare the values", if not { "!=" } else { "==" }),
        };

        let Some(text) = self.own_source.text.get(value.span.start..value.span.end) else {
            return wrong;
        };
        let write = if truth == not { format!("not ({text})") } else { text.to_owned() };
        let wrong = wrong.or("test the bool", write.clone());
        if left.span.start == span.start && right.span.end == span.end {
            wrong.same(span, &write)
        } else {
            wrong
        }
    }
}

/// Whether the outer type denotes an object rather than a value.
fn has_identity(ty: &Type) -> bool {
    match ty {
        Type::Class(name, _) => !name.is_error,
        Type::Iterator(_) => true,
        ty if ty.is_container() => true,
        _ => false,
    }
}
