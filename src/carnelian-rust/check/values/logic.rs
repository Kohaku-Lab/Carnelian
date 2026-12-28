//! What is true: conditions, comparisons and choices.

use crate::check::checker::Checker;
use crate::check::values::value::fitted;
use crate::diagnostics::Kind;
use crate::program::{Comparison, Expr, ExprKind, Logic};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A value that decides something, as a bool.
    pub fn condition(&mut self, value: &tree::Expr) -> Expr {
        let kind = match &value.kind {
            tree::ExprKind::Not(inner) => ExprKind::Not(Box::new(self.condition(inner))),
            tree::ExprKind::Logic { op, left, right } => {
                let left = Box::new(self.condition(left));
                let right = Box::new(self.condition(right));
                ExprKind::Logic { op: *op, left, right }
            }
            _ => {
                let value = self.value(value);
                return self.truth(value);
            }
        };

        Expr { kind, ty: Type::Bool, span: value.span }
    }

    /// Whether a value counts as true, as a bool.
    pub fn truth(&mut self, value: Expr) -> Expr {
        let span = value.span;

        let message = match &value.ty {
            Type::Bool | Type::Broken => return value,
            Type::None => "this gives nothing, and here it has to be true or not".to_owned(),
            Type::Class(name) => format!("a `{name}` is always true"),
            _ => return Expr { kind: ExprKind::Truth(Box::new(value)), ty: Type::Bool, span },
        };

        self.wrong(Kind::Type, span, message);
        self.broken_at(span)
    }

    /// `left and right` or `left or right`, which gives one of both.
    pub fn logic(
        &mut self,
        op: Logic,
        left: &tree::Expr,
        right: &tree::Expr,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        let word = if op == Logic::And { "and" } else { "or" };
        let left = self.value_as(left, wanted);
        let left = fitted(left, wanted.unwrap_or(&Type::Broken));
        let ty = left.ty.clone();
        let right = self.expected(right, &ty, |given| {
            format!("`{word}` gives one of both, and they are {ty} and {given}")
        });

        if ty == Type::Bool || ty == Type::Broken {
            let (left, right) = (Box::new(left), Box::new(right));
            return (ExprKind::Logic { op, left, right }, ty);
        }

        self.once("value", left, |checker, value| {
            let span = value.span;
            let condition = Box::new(checker.truth(value.clone()));
            let (yes, no) = match op {
                Logic::And => (Box::new(right), Box::new(value)),
                Logic::Or => (Box::new(value), Box::new(right)),
            };
            Expr { kind: ExprKind::Choice { condition, yes, no }, ty, span }
        })
    }

    /// `yes if condition else no`.
    pub fn choice(
        &mut self,
        condition: &tree::Expr,
        yes: &tree::Expr,
        no: &tree::Expr,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        let condition = Box::new(self.condition(condition));
        let yes = self.value_as(yes, wanted);
        let yes = fitted(yes, wanted.unwrap_or(&Type::Broken));

        let ty = yes.ty.clone();
        let no = self.expected(no, &ty, |given| {
            format!("this is one of both, and they are {ty} and {given}")
        });
        (ExprKind::Choice { condition, yes: Box::new(yes), no: Box::new(no) }, ty)
    }

    /// `first < second < third`. Each value is worked out once, and none after a comparison that
    /// does not hold.
    pub fn compared(
        &mut self,
        first: &tree::Expr,
        rest: &[(Comparison, tree::Expr)],
        span: Span,
    ) -> (ExprKind, Type) {
        let first = self.value(first);
        let rest: Vec<(Comparison, Expr)> =
            rest.iter().map(|(op, value)| (*op, self.value(value))).collect();

        let kind = self.chain(first, rest.into_iter().peekable(), span);
        (kind, Type::Bool)
    }

    /// The comparisons that begin with `left`.
    fn chain(
        &mut self,
        left: Expr,
        mut rest: std::iter::Peekable<std::vec::IntoIter<(Comparison, Expr)>>,
        span: Span,
    ) -> ExprKind {
        let Some((op, right)) = rest.next() else {
            return ExprKind::Bool(true);
        };
        if rest.peek().is_none() {
            return self.compare(op, left, right, span);
        }

        let (kind, _) = self.once("left", left, |checker, left| {
            let (kind, ty) = checker.once("next", right, |checker, next| {
                let first = checker.compare(op, left, next.clone(), span);
                let others = checker.chain(next, rest, span);
                let of_bool = |kind| Box::new(Expr { kind, ty: Type::Bool, span });

                let (left, right) = (of_bool(first), of_bool(others));
                Expr { kind: ExprKind::Logic { op: Logic::And, left, right }, ty: Type::Bool, span }
            });
            Expr { kind, ty, span }
        });
        kind
    }

    /// One comparison.
    fn compare(&mut self, op: Comparison, left: Expr, right: Expr, span: Span) -> ExprKind {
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

        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        let is_same = left.ty.takes(&right.ty) || left.ty.is_number() && right.ty.is_number();
        let fits = is_same && left.ty != Type::None && (is_equality || left.ty.has_order());
        if !fits {
            let (mark, left, right) = (op.mark(), &left.ty, &right.ty);
            let message = format!("`{mark}` cannot compare {left} and {right}");
            self.wrong(Kind::Type, span, message);
            return ExprKind::Broken;
        }

        // A written int is as good as a float. Another one is compared as it is.
        let is_written = |one: &Expr| matches!(one.kind, ExprKind::Int(_));
        let left = if is_written(&left) { fitted(left, &right.ty) } else { left };
        let right = if is_written(&right) { fitted(right, &left.ty) } else { right };
        ExprKind::Compare { op, left: Box::new(left), right: Box::new(right) }
    }

    /// `item in of`.
    fn contained(&mut self, item: Expr, of: Expr) -> ExprKind {
        let wanted = match &of.ty {
            Type::List(item) => (**item).clone(),
            Type::Dict(key, _) => (**key).clone(),
            Type::Str => Type::Str,
            other => {
                let message =
                    format!("`in` looks into a list, a dict or a str, and this is {other}");
                self.wrong(Kind::Type, of.span, message);
                return ExprKind::Broken;
            }
        };

        let item = fitted(item, &wanted);
        if !wanted.takes(&item.ty) {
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
