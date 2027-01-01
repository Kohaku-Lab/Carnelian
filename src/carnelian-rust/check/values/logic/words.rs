//! What is true: conditions, comparisons and choices.

use crate::check::checker::Checker;
use crate::check::values::calls::{says_no_type, widened};
use crate::check::values::fitting::known;
use crate::diagnostics::Kind;
use crate::program::{Comparison, Expr, ExprKind, Logic};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `of is None`, or `of is not None`.
    pub fn is_none(&mut self, of: Expr, is_not: bool) -> (ExprKind, Type) {
        let of = match of {
            Expr { kind: ExprKind::Known(inner), .. } => *inner,
            of => of,
        };

        match &of.ty {
            Type::None if matches!(of.kind, ExprKind::Nothing) => {
                (ExprKind::Bool(!is_not), Type::Bool)
            }
            Type::Maybe(_) => (ExprKind::IsNone { of: Box::new(of), is_not }, Type::Bool),
            Type::None if of.stored_none() => self.once("part", of, |_, part| Expr {
                kind: ExprKind::Bool(!is_not),
                ty: Type::Bool,
                span: part.span,
            }),

            Type::Broken => self.broken(),
            ty => {
                self.wrong(Kind::Type, of.span, format!("this is {ty}, and never None"));
                self.broken()
            }
        }
    }

    /// A value that decides something, as a bool.
    pub fn condition(&mut self, value: &tree::Expr) -> Expr {
        let kind = match &value.kind {
            tree::ExprKind::Not(inner) => ExprKind::Not(Box::new(self.condition(inner))),
            tree::ExprKind::Logic { op, left, right } => {
                let first = Box::new(self.condition(left));
                let is_and = *op == Logic::And;

                let right = self.supposing(left, is_and, |checker| checker.condition(right));
                ExprKind::Logic { op: *op, left: first, right: Box::new(right) }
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
        if let Some(one) = self.special(&value, "__bool__", Vec::new(), span) {
            return one;
        }
        if let Some(one) = self.special(&value, "__len__", Vec::new(), span) {
            return Expr { kind: ExprKind::Truth(Box::new(one)), ty: Type::Bool, span };
        }

        let message = match &value.ty {
            Type::Bool | Type::Broken => return value,
            Type::None => "this gives nothing, and here it has to be true or not".to_owned(),
            Type::Distinct(_, base) => {
                self.wrong_type(
                    span,
                    format!("{} needs an explicit test", value.ty),
                    "test its value",
                    format!("{}(...)", base.widened()),
                );
                return self.broken_at(span);
            }

            Type::Maybe(inner) if inner.union().is_some() => {
                let message = format!("test whether {} has a value", value.ty);
                self.wrong_type(span, message, "ask for it", "x is not None".to_owned());
                return self.broken_at(span);
            }
            Type::Enum(one) if !one.members.is_empty() => {
                let message = format!("test the type before using {} as a condition", value.ty);
                let test = format!("isinstance(x, {})", one.members[0]);
                self.wrong_type(span, message, "ask which one", test);
                return self.broken_at(span);
            }

            Type::Class(..) | Type::Any(..) | Type::Enum(_) | Type::Tuple(_) => {
                return self.is_always_true(&value, span);
            }
            Type::Rust(one) => format!("a `{}` is always true", one.name()),
            Type::Param(_) | Type::Function(_) => {
                format!("nobody knows whether {} is true", value.ty)
            }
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
        let asked = left;
        let start = self.found.len();
        let left = self.value_as(left, wanted);
        if op == Logic::Or && self.found.len() > start {
            self.suggest_fallback(start, asked, right);
        }

        if op == Logic::Or && matches!(left.ty, Type::Maybe(_)) {
            return self.or_else(asked, left, right);
        }

        let left = self.fit(left, wanted.unwrap_or(&Type::Broken));
        let ty = match wanted {
            Some(_) => left.ty.clone(),
            None => self.with_other(left.ty.clone(), right, Some((asked, op == Logic::And))),
        };
        let left = self.fit(left, &ty);
        let right = self.supposing(asked, op == Logic::And, |checker| {
            checker.expected(right, &ty, |given| {
                format!("`{word}` gives one of both, and they are {ty} and {given}")
            })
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

    /// `left or right`, where `left`, which is `asked`, may be `None`. It is not when it is given.
    fn or_else(&mut self, asked: &tree::Expr, left: Expr, right: &tree::Expr) -> (ExprKind, Type) {
        let (whole, inner) = (left.ty.clone(), left.ty.bare().clone());
        let is_none = matches!(right.kind, tree::ExprKind::None);
        let wanted = if is_none { &whole } else { &inner };

        let right = self.supposing(asked, false, |checker| checker.value_as(right, Some(wanted)));
        let target = if matches!(right.ty, Type::Maybe(_)) { &whole } else { &inner };
        let right = self.fit(right, target);
        let ty = if inner.takes(&right.ty) { inner } else { whole };
        if !ty.takes(&right.ty) {
            let message = format!("`or` gives one of both, and they are {ty} and {}", right.ty);
            self.wrong(Kind::Type, right.span, message);
        }

        self.once("value", left, |checker, value| {
            let span = value.span;
            let condition = Box::new(checker.truth(value.clone()));
            let yes = if ty == value.ty { value } else { known(value) };
            let kind = ExprKind::Choice { condition, yes: Box::new(yes), no: Box::new(right) };
            Expr { kind, ty, span }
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
        let (asked, condition) = (condition, Box::new(self.condition(condition)));

        // A `None` on one side takes its type from the other.
        let is_none = |one: &tree::Expr| matches!(one.kind, tree::ExprKind::None);
        let other = (wanted.is_none() && is_none(yes)).then(|| {
            let found = self.found.len();
            let other = self.supposing(asked, false, |checker| checker.value(no));
            self.found.truncate(found);
            other.ty.or_none()
        });
        let wanted = wanted.or(other.as_ref());

        let yes = self.supposing(asked, true, |checker| checker.value_as(yes, wanted));
        let (yes, no) = self.alternatives(yes, no, wanted, Some(asked));
        let ty = yes.ty.clone();
        (ExprKind::Choice { condition, yes, no }, ty)
    }

    /// `first < second < third`. Each value is worked out once, and none after a comparison that
    /// does not hold.
    pub fn compared(
        &mut self,
        first: &tree::Expr,
        rest: &[(Comparison, tree::Expr)],
        span: Span,
    ) -> (ExprKind, Type) {
        let mut others: Vec<(Comparison, Expr)> = Vec::new();
        let wanted = match (&first.kind, rest.first()) {
            (tree::ExprKind::List(items), Some((op, right)))
                if items.is_empty() && !matches!(op, Comparison::In | Comparison::NotIn) =>
            {
                let next = self.value(right);
                let ty = next.ty.clone();
                others.push((*op, next));
                Some(ty)
            }

            (tree::ExprKind::List(_), Some((Comparison::Equal | Comparison::Differs, right))) => {
                self.list_context(right)
            }
            _ => None,
        };

        let first = self.value_as(first, wanted.as_ref());
        let mut range = None;
        for (op, value) in &rest[others.len()..] {
            if others.len() + 1 == rest.len() && matches!(op, Comparison::In | Comparison::NotIn) {
                if let Some(args) = self.coordinates(value) {
                    range = Some((args, *op == Comparison::NotIn));
                    break;
                }
            }

            // One that holds nothing is as good as what stands before it.
            let before = others.last().map_or(&first, |(_, one)| one).ty.clone();
            let is_many = matches!(before, Type::List(_) | Type::Set(_) | Type::Dict(..));
            let union_list = matches!(op, Comparison::Equal | Comparison::Differs)
                && matches!(&before, Type::List(item) if item.bare().union().is_some());
            let wanted = (union_list || is_many && says_no_type(value)).then_some(before);
            others.push((*op, self.value_as(value, wanted.as_ref())));
        }

        let kind = self.chain(first, others.into_iter(), range, span);
        (kind, Type::Bool)
    }

    /// The type of a list beside a literal, without evaluating either side early.
    fn list_context(&self, right: &tree::Expr) -> Option<Type> {
        let tree::ExprKind::Name(name) = &right.kind else { return None };
        let ty = self.meaning(name)?.place.ty.clone();
        matches!(&ty, Type::List(item) if item.bare().union().is_some()).then_some(ty)
    }

    /// The comparisons that begin with `left`.
    fn chain(
        &mut self,
        left: Expr,
        mut rest: std::vec::IntoIter<(Comparison, Expr)>,
        range: Option<(Vec<Expr>, bool)>,
        span: Span,
    ) -> ExprKind {
        let Some((op, right)) = rest.next() else {
            return match range {
                Some((args, negate)) => self.in_range(left, args, negate, span),
                None => ExprKind::Bool(true),
            };
        };
        if rest.len() == 0 && range.is_none() {
            return self.compare(op, left, right, span);
        }

        let (left, right) = Self::same_width(left, right);

        let (kind, _) = self.once("left", left, |checker, left| {
            let (kind, ty) = checker.once("next", right, |checker, next| {
                let (left, next) = (widened(left), widened(next));
                let first = checker.compare(op, left, next.clone(), span);
                let others = checker.chain(next, rest, range, span);
                let of_bool = |kind| Box::new(Expr { kind, ty: Type::Bool, span });

                let (left, right) = (of_bool(first), of_bool(others));
                Expr { kind: ExprKind::Logic { op: Logic::And, left, right }, ty: Type::Bool, span }
            });
            Expr { kind, ty, span }
        });
        kind
    }
}
