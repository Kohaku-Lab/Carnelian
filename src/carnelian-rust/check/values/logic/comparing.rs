//! One comparison, and `in`.

use crate::check::checker::Checker;
use crate::check::values::calls::as_it_is;
use crate::check::values::value::fitted;
use crate::diagnostics::Kind;
use crate::program::{Comparison, Expr, ExprKind};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// One comparison.
    pub fn compare(&mut self, op: Comparison, left: Expr, right: Expr, span: Span) -> ExprKind {
        if left.ty == Type::Broken || right.ty == Type::Broken {
            return ExprKind::Broken;
        }

        match op {
            Comparison::In => return self.contained(left, right),
            Comparison::NotIn => {
                let kind = self.contained(left, right);
                return ExprKind::Not(Box::new(Expr { kind, ty: Type::Bool, span }));
            }
            _ => {}
        }

        if let Some(kind) = self.compared_by(op, &left, &right, span) {
            return kind;
        }

        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        if is_equality && [&left, &right].iter().any(|one| matches!(one.kind, ExprKind::Nothing)) {
            let write = if op == Comparison::Equal { "x is None" } else { "x is not None" };
            let message = "`None` is asked for with `is`".to_owned();
            self.wrong_type(span, message, "ask for it", write.to_owned());
            return ExprKind::Broken;
        }

        // One that may be `None` is equal to a value when it is that value.
        let may_be = [&left.ty, &right.ty].into_iter().find(|ty| matches!(ty, Type::Maybe(_)));
        let (left, right) = match may_be.cloned() {
            Some(ty) if is_equality && left.ty.bare() == right.ty.bare() => {
                (fitted(left, &ty), fitted(right, &ty))
            }
            _ => (left, right),
        };

        let has_equal = self.has_equal(&left.ty) && self.has_equal(&right.ty);
        let is_same =
            has_equal && left.ty.takes(&right.ty) || left.ty.is_number() && right.ty.is_number();
        let is_set_order = matches!(left.ty, Type::Set(_));
        let fits = is_same
            && left.ty != Type::None
            && (is_equality || is_set_order || self.can_be_ordered(&left.ty));
        if !fits {
            self.not_compared(op, &left.ty, &right.ty, span);
            return ExprKind::Broken;
        }

        Self::comparison(op, left, right)
    }

    /// Two numbers in their original width when stored the same way.
    pub(super) fn same_width(left: Expr, right: Expr) -> (Expr, Expr) {
        let same = matches!((&left.kind, &right.kind),
            (ExprKind::Widened(a), ExprKind::Widened(b)) if a.ty == b.ty);
        if same {
            (as_it_is(left), as_it_is(right))
        } else {
            (left, right)
        }
    }

    /// The comparison itself, with the conversions that it needs.
    fn comparison(op: Comparison, left: Expr, right: Expr) -> ExprKind {
        let (left, right) = Self::same_width(left, right);

        // A written int is as good as a float. Another one is compared as it is.
        let is_written = |one: &Expr| matches!(one.kind, ExprKind::Int(_));
        let left = if is_written(&left) { fitted(left, &right.ty) } else { left };
        let right = if is_written(&right) { fitted(right, &left.ty) } else { right };
        ExprKind::Compare { op, left: Box::new(left), right: Box::new(right) }
    }

    /// Says that two types cannot be compared.
    fn not_compared(&mut self, op: Comparison, left: &Type, right: &Type, span: Span) {
        let message = format!("`{}` cannot compare {left} and {right}", op.mark());
        match (left, right) {
            (Type::Distinct(_, base), _) | (_, Type::Distinct(_, base)) => {
                let write = format!("{}(...)", base.widened());
                self.wrong_type(span, message, "compare the values inside", write);
            }

            (Type::Param(one), Type::Param(other)) if one.name == other.name => {
                let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
                let bound = if is_equality { "Equal" } else { "Ordered" };
                let write = format!("[{}: {bound}]", one.name);
                self.wrong_type(span, message, "say that it can", write);
            }
            _ => self.wrong(Kind::Type, span, message),
        }
    }

    /// `item in of`.
    fn contained(&mut self, item: Expr, of: Expr) -> ExprKind {
        let span = of.span;
        if let Some(one) = self.special(&of, "__contains__", vec![item.clone()], span) {
            return one.kind;
        }

        let wanted = match &of.ty {
            Type::List(item) | Type::Set(item) => (**item).clone(),
            Type::Bytes => Type::Int,
            Type::Dict(key, _) => (**key).clone(),
            Type::Str => Type::Str,
            other => {
                let message =
                    format!("`in` looks into a list, a dict, a set or a str, and not {other}");
                self.wrong(Kind::Type, of.span, message);
                return ExprKind::Broken;
            }
        };

        if !self.has_equal(&wanted) {
            let message = format!("nobody knows whether two of {wanted} are the same");
            self.wrong(Kind::Type, item.span, message);
            return ExprKind::Broken;
        }

        let item = match &item.kind {
            ExprKind::Widened(one) if one.ty == wanted => as_it_is(item),
            _ => fitted(item, &wanted),
        };
        let is_number_in_list = matches!(of.ty, Type::List(_)) && *wanted.widened() == item.ty;
        if !wanted.takes(&item.ty) && !is_number_in_list {
            let message = format!("a {} is never in a {}", item.ty, of.ty);
            self.wrong(Kind::Type, item.span, message);
        }
        if !item.does_something() {
            return ExprKind::Contains { of: Box::new(of), item: Box::new(item) };
        }

        let (kind, _) = self.once("item", item, |_, item| {
            let span = item.span;
            let kind = ExprKind::Contains { of: Box::new(of), item: Box::new(item) };
            Expr { kind, ty: Type::Bool, span }
        });
        kind
    }
}
