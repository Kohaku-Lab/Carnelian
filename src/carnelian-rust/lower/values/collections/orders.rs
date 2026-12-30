//! Which of two values comes first.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::{Lowered, Rep};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// Whether comparing items has no effects or failures of its own.
    pub fn simple_order(ty: &Type) -> bool {
        matches!(ty, Type::Int | Type::Str | Type::Bool | Type::Bytes)
            || matches!(ty, Type::Tuple(parts) if parts.iter().all(Self::simple_order))
    }

    /// The order of two values of type `ty`.
    pub fn compare(&mut self, left: &Lowered, right: &Lowered, ty: &Type, span: Span) -> Expr {
        let (left, right) = (left.clone(), right.clone());

        if *ty == Type::Float {
            let line = self.line(span);
            return self.help(Helper::Order, vec![left.expr, right.expr, line]);
        }

        if needs_partial_order(ty) {
            let line = self.line(span);
            let args = [left, right].map(|one| match one.rep {
                Rep::Plain => one.expr.borrow(),
                _ => one.read(),
            });
            let args = args.into_iter().chain([line]).collect();
            return self.help(Helper::OrderAny, args);
        }

        let right = match right.rep {
            Rep::Plain => right.expr.borrow(),
            _ => right.read(),
        };
        left.expr.method("cmp", vec![right])
    }
}

/// Whether this type or an item inside it supplies only `PartialOrd`.
pub fn needs_partial_order(ty: &Type) -> bool {
    ty.has(&|one| {
        matches!(one, Type::Float | Type::Param(_) | Type::Class(..) | Type::Enum(_))
            || matches!(one, Type::Sized(size) if size.is_float())
            || matches!(one, Type::Distinct(_, base) if !base.is_key())
    })
}
