//! What is true.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::lower::values::{text, Lowered, Rep};
use crate::program::{self, Comparison};
use crate::types::Type;

impl Lowerer<'_> {
    /// Whether a value counts as true.
    pub fn truth(&mut self, value: &program::Expr) -> Expr {
        let differs = Sign::Comparison(Comparison::Differs);

        match &value.ty {
            Type::Int => Expr::binary(self.plain(value), differs, Expr::Int(0)),
            Type::Float => Expr::binary(self.plain(value), differs, Expr::Float(0.0)),
            Type::Maybe(inner) => self.truth_inside(value, inner),
            _ => self.plain(value).method("is_empty", vec![]).turned(),
        }
    }

    /// `left op right`.
    pub fn compared(
        &mut self,
        op: Comparison,
        left: &program::Expr,
        right: &program::Expr,
    ) -> Expr {
        let sign = Sign::Comparison(op);

        match (&left.ty, &right.ty) {
            // The helper gives a float that stands to zero as the int stands to the float.
            (Type::Int, Type::Float) => {
                let args = vec![self.plain(left), self.plain(right)];
                Expr::binary(self.help(Helper::Exact, args), sign, Expr::Float(0.0))
            }
            (Type::Float, Type::Int) => {
                let args = vec![self.plain(right), self.plain(left)];
                Expr::binary(Expr::Float(0.0), sign, self.help(Helper::Exact, args))
            }

            (Type::Maybe(_), _) => Expr::binary(self.read(left), sign, self.read(right)),
            (Type::Str, _) => {
                let (left, right) = (self.value(left), self.value(right));
                let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
                match is_equality && are_equal_as_they_are(&left, &right) {
                    true => Expr::binary(left.expr, sign, right.expr),
                    false => Expr::binary(text(left), sign, text(right)),
                }
            }
            (ty, _) if ty.is_plain() => Expr::binary(self.plain(left), sign, self.plain(right)),
            _ => Expr::binary(self.value(left).seen(), sign, self.value(right).seen()),
        }
    }

    /// `item in of`.
    pub fn contains(&mut self, of: &program::Expr, item: &program::Expr) -> Expr {
        if of.ty == Type::Str {
            let item = text(self.value(item));
            return self.plain(of).method("contains", vec![item]);
        }

        if let Type::Dict(..) = of.ty {
            let key = self.key(item);
            return self.plain(of).method("contains_key", vec![key]);
        }

        let list = self.plain(of);

        match &item.ty {
            Type::Str | Type::List(_) => {
                let one = self.plan.free("one");
                let equal = Sign::Comparison(Comparison::Equal);
                let value = Expr::binary(Expr::Name(one.clone()), equal, self.value(item).seen());
                let closure = Expr::Closure { params: vec![one], value: Box::new(value) };
                list.method("iter", vec![]).method("any", vec![closure])
            }
            ty if ty.is_plain() => list.method("contains", vec![self.plain(item).borrow()]),
            Type::Maybe(_) => list.method("contains", vec![self.owned(item).borrow()]),
            _ => list.method("contains", vec![self.read(item)]),
        }
    }
}

/// Whether Rust compares two texts the way they are held.
fn are_equal_as_they_are(left: &Lowered, right: &Lowered) -> bool {
    match (left.rep, right.rep) {
        (Rep::Ref, other) => matches!(other, Rep::Ref | Rep::Slice),
        (_, other) => other != Rep::Ref,
    }
}
