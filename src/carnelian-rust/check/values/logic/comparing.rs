//! One comparison, and `in`.

use crate::check::checker::Checker;
use crate::check::values::calls::{as_it_is, written_in};
use crate::check::values::collections::Part;
use crate::check::values::fitting::fitted;
use crate::diagnostics::Kind;
use crate::program::{Ask, Comparison, Expr, ExprKind, Source, Test};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// One comparison.
    pub fn compare(&mut self, op: Comparison, left: Expr, right: Expr, span: Span) -> ExprKind {
        if left.ty == Type::Broken || right.ty == Type::Broken {
            return ExprKind::Broken;
        }

        match op {
            Comparison::Is | Comparison::IsNot => return self.identity(op, left, right, span),
            Comparison::In => return self.contained(left, right, span),
            Comparison::NotIn => {
                let kind = self.contained(left, right, span);
                return ExprKind::Not(Box::new(Expr { kind, ty: Type::Bool, span }));
            }
            _ => {}
        }

        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        if is_equality && [&left, &right].iter().any(|one| matches!(one.kind, ExprKind::Nothing)) {
            let write = if op == Comparison::Equal { "x is None" } else { "x is not None" };
            let message = "`None` is asked for with `is`".to_owned();
            self.wrong_type(span, message, "ask for it", write.to_owned());
            return ExprKind::Broken;
        }

        let (left, right) = if is_equality { self.as_cases(left, right) } else { (left, right) };

        if let Some(kind) = self.compared_by(op, &left, &right, span) {
            return kind;
        }

        let (left, right) = self.of_one_class(left, right);
        let (left, right) = self.numeric_pair(left, right);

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

        self.asks(&left.ty, Ask::Compared, span);
        Self::comparison(op, left, right)
    }

    /// Wrap a member before looking for `__eq__`: only two present values of the same case ask it.
    fn as_cases(&mut self, left: Expr, right: Expr) -> (Expr, Expr) {
        let (a, b) = (&left.ty, &right.ty);
        let optional = matches!(a, Type::Maybe(_)) || matches!(b, Type::Maybe(_));
        let classes = matches!((a, b), (Type::Class(..), Type::Class(..)));
        if a == b || !optional && !classes && a.union().is_none() && b.union().is_none() {
            return (left, right);
        }

        // Try both declared alternatives, lifting either when the other value may be absent.
        // Numeric equality keeps its own widths: fitting a large integer to a float loses precision.
        for base in [a.bare(), b.bare()] {
            if base.is_number() && a.bare() != b.bare() {
                continue;
            }

            let target = if optional { base.clone().or_none() } else { base.clone() };
            let x = self.fit(left.clone(), &target);
            let y = self.fit(right.clone(), &target);
            if x.ty == target && y.ty == target {
                return (x, y);
            }
        }
        (left, right)
    }

    /// Two objects as those of one class, if one of them is of a kind of the other's.
    fn of_one_class(&mut self, left: Expr, right: Expr) -> (Expr, Expr) {
        let (Type::Class(one, _), Type::Class(other, _)) = (&left.ty, &right.ty) else {
            return (left, right);
        };
        if self.is_kind_of(one, other) {
            let ty = right.ty.clone();
            return (self.as_any(left, &ty), right);
        }
        let ty = left.ty.clone();
        (left, self.as_any(right, &ty))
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
        let (left, right) = match is_told_apart(op, &left, &right) {
            true => in_its_width(left, right),
            false => (left, right),
        };

        if matches!((&left.ty, &right.ty), (Type::BigInt, Type::Int) | (Type::Int, Type::BigInt)) {
            let left = Box::new(fitted(left, &Type::BigInt));
            let right = Box::new(fitted(right, &Type::BigInt));
            return ExprKind::Compare { op, left, right };
        }

        // A literal can stand for a float only if the conversion preserves it exactly.
        let is_written =
            |one: &Expr| matches!(one.kind, ExprKind::Int(n) if n as f64 as i128 == i128::from(n));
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

            _ => match self.bound_for(op, left).filter(|_| left == right) {
                Some(bound) => self.wrong_type(span, message, "say that it can", bound),
                None => self.wrong(Kind::Type, span, message),
            },
        }
    }

    /// `item in g` for an iterator, up to the first equal item.
    fn search_iterator(&mut self, item: Expr, of: Expr, span: Span) -> ExprKind {
        let Type::Iterator(one) = &of.ty else { return ExprKind::Broken };
        let ty = one.gives.clone();
        let part = Part::of(ty.clone(), &of);
        let fails = if one.raises.is_empty() {
            None
        } else {
            let site = self.broken_at(span);
            self.failures(&site, &one.raises, "item in iterator")
        };

        self.change_by_call(&of, span);
        let source = Source::Iter { of, ty, fails };
        let (each, candidate) = self.every_item(source, &part, span);
        // Keep the original width when comparing two numbers.
        let item = if item.ty.is_number() && candidate.ty.is_number() {
            item
        } else {
            self.fit(item, &candidate.ty)
        };

        self.once("item", item, |c, item| {
            let kind = c.compare(Comparison::Equal, candidate, item, span);
            let condition = Expr { kind, ty: Type::Bool, span };
            let kind = ExprKind::Test(Box::new(Test { is_all: false, each, condition }));
            Expr { kind, ty: Type::Bool, span }
        })
        .0
    }

    /// `item in of` evaluates the left operand before the receiver.
    fn contained(&mut self, item: Expr, of: Expr, span: Span) -> ExprKind {
        if matches!(of.ty, Type::Iterator(_)) {
            return self.search_iterator(item, of, span);
        }

        let of = self.sequence(of);
        if let Some(test) = self.compare_fields(&of, &item) {
            return test;
        }
        let item = match (&item.kind, &of.ty) {
            (ExprKind::Widened(one), Type::List(t) | Type::Set(t) | Type::Dict(t, _))
                if one.ty == **t =>
            {
                as_it_is(item)
            }
            _ => item,
        };

        let literal_texts = matches!(
            &of.kind,
            ExprKind::List(items) | ExprKind::Fixed(items)
                if item.ty == Type::Str
                    && items.iter().all(|one| matches!(one.kind, ExprKind::Text(_)))
        );

        let loops_over = match &of.ty {
            Type::Bytes => true,
            Type::List(inner) => {
                matches!(**inner, Type::Sized(_)) || (item.ty.is_slice() && !literal_texts)
            }
            _ => false,
        };
        let quiet_right = !of.may_act_or_stop() || literal_texts;
        if !item.may_act_or_stop() || (quiet_right && !loops_over) {
            return self.contains(item, of);
        }

        let (kind, _) = self.once("item", item, |c, item| {
            let span = item.span;
            Expr { kind: c.contains(item, of), ty: Type::Bool, span }
        });
        kind
    }

    /// Membership using `__contains__` or a built-in collection.
    fn contains(&mut self, item: Expr, of: Expr) -> ExprKind {
        let span = of.span;
        if let Some(one) = self.special(&of, "__contains__", vec![item.clone()], span) {
            return one.kind;
        }
        self.infer_member(&of, &item);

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

        self.asks(&wanted, Ask::Compared, item.span);
        let item = self.fit(item, &wanted);
        let is_number_in_list = matches!(of.ty, Type::List(_)) && *wanted.widened() == item.ty;
        if !wanted.takes(&item.ty) && !is_number_in_list {
            let message = format!("a {} is never in a {}", item.ty, of.ty);
            self.wrong(Kind::Type, item.span, message);
        }
        ExprKind::Contains { of: Box::new(of), item: Box::new(item) }
    }
}

/// Whether one of these is an int with less room and the other one is written out and fits, so that Rust can compare
/// them there. It has no `x >= 0` for a number that is never below zero.
fn is_told_apart(op: Comparison, left: &Expr, right: &Expr) -> bool {
    let (sized, number, is_first) = match (&left.kind, &right.kind) {
        (ExprKind::Widened(sized), ExprKind::Int(number)) => (sized, *number, true),
        (ExprKind::Int(number), ExprKind::Widened(sized)) => (sized, *number, false),
        _ => return false,
    };
    let Type::Sized(size) = sized.ty else {
        return false;
    };

    let has = |number: Option<i64>| number.is_some_and(|number| size.holds(number));
    let is_least = !has(number.checked_sub(1));
    let is_most = !has(number.checked_add(1)) && number != i64::MAX;
    let says_nothing = match op {
        Comparison::Less | Comparison::GreaterOrEqual if is_first => is_least,
        Comparison::Less | Comparison::GreaterOrEqual => is_most,
        Comparison::Greater | Comparison::LessOrEqual if is_first => is_most,
        Comparison::Greater | Comparison::LessOrEqual => is_least,
        _ => false,
    };
    !size.is_float() && has(Some(number)) && !says_nothing
}

/// These two, both with the type of the one that has less room.
fn in_its_width(left: Expr, right: Expr) -> (Expr, Expr) {
    let (left, right) = (as_it_is(left), as_it_is(right));
    match (&left.ty, &right.ty) {
        (Type::Sized(size), _) => {
            let right = written_in(right, *size);
            (left, right)
        }
        (_, Type::Sized(size)) => (written_in(left, *size), right),
        _ => (left, right),
    }
}
