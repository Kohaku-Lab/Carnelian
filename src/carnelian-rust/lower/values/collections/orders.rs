//! Which of two values comes first.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::names::{method_name, name, path, type_name};
use crate::lower::types::{owned, read};
use crate::lower::values::{Lowered, Rep};
use crate::program::{Expr as Expression, ExprKind, Key, Sort};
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

    /// Whether computing a key may act or stop, treating quiet local key functions as pure.
    pub(super) fn key_may_act_or_stop(&self, expr: &Expression) -> bool {
        match &expr.kind {
            ExprKind::Call { function, types, args, .. }
                if types.is_empty()
                    && args.len() == 1
                    && !args[0].may_act_or_stop()
                    && self.shown.direct_keys.contains_key(&(None, function.clone())) =>
            {
                false
            }
            ExprKind::CallMethod { class, name: method, of, types, args, .. }
                if types.is_empty()
                    && args.is_empty()
                    && !of.may_act_or_stop()
                    && self
                        .shown
                        .direct_keys
                        .contains_key(&(Some(class.clone()), method.clone())) =>
            {
                false
            }
            _ => expr.may_act_or_stop(),
        }
    }

    /// A bare function or inherent method path for `sort_by_key` when Rust types match `&T -> K`.
    pub(super) fn direct_key_fn(&self, sort: &Sort, key: &Key, is_copied: bool) -> Option<Expr> {
        if is_copied || read(&sort.ty) != format!("&{}", owned(&sort.ty)) {
            return None;
        }
        match &key.value.kind {
            ExprKind::Call { function, types, args, .. }
                if types.is_empty()
                    && matches!(args.as_slice(), [arg] if matches!(arg.kind, ExprKind::Local(v) if v == key.item))
                    && self.shown.direct_keys.get(&(None, function.clone())) == Some(&sort.ty) =>
            {
                Some(Expr::Name(path(function, name)))
            }
            ExprKind::CallMethod { class, name: method, of, types, args, .. }
                if types.is_empty()
                    && args.is_empty()
                    && matches!(of.kind, ExprKind::Local(v) if v == key.item)
                    && self.far_trait(class, method).is_none()
                    && self.shown.direct_keys.get(&(Some(class.clone()), method.clone()))
                        == Some(&sort.ty) =>
            {
                Some(Expr::Name(format!("{}::{}", type_name(class), method_name(method))))
            }
            _ => None,
        }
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
