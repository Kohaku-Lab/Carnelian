//! Whether evaluating a value may have an effect or stop the program.

use crate::program::{Const, ConstRef, Expr, ExprKind};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Const {
    /// Which reference to emit, including when another module imports this name.
    pub fn reference(&self) -> ConstRef {
        ConstRef { name: self.name.clone(), lazy: !self.value.is_static_value() }
    }
}

impl Expr {
    /// Whether evaluating this expression can suspend its enclosing function.
    pub fn waits(&self) -> bool {
        let mut waits = false;
        self.walk(&mut |one| {
            waits |= match &one.kind {
                ExprKind::Call { is_async, .. } | ExprKind::CallMethod { is_async, .. } => {
                    *is_async
                }
                ExprKind::CallStatic(call) => call.is_async,
                ExprKind::Rust(call) => call.is_async,
                _ => false,
            };
        });
        waits
    }

    /// A stored `None` is a value, unlike a call that returns nothing.
    pub fn stored_none(&self) -> bool {
        if self.ty != Type::None {
            return false;
        }
        match self.kind {
            ExprKind::Local(_) | ExprKind::Part { .. } => true,
            ExprKind::Entry { .. } | ExprKind::Index { .. } => true,
            ExprKind::Method { method, .. } => {
                matches!(method, Method::Get | Method::SetDefault | Method::Pop)
            }
            _ => false,
        }
    }

    /// Whether this folded value can stand directly in a Rust `const`.
    pub fn is_static_value(&self) -> bool {
        if !self.ty.is_plain() && !matches!(self.ty, Type::Str | Type::Bytes) {
            return false;
        }
        match &self.kind {
            ExprKind::Const(one) => !one.lazy,
            ExprKind::ClassConst { lazy, .. } => !lazy,

            ExprKind::Int(_)
            | ExprKind::Limit(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Nothing => true,

            ExprKind::Tuple(_)
            | ExprKind::Variant { .. }
            | ExprKind::Narrowed(_)
            | ExprKind::Some(_)
            | ExprKind::Distinct(_) => self.children().into_iter().all(Self::is_static_value),
            _ => false,
        }
    }

    /// Whether working it out may do more than give a value, or take long.
    pub fn does_something(&self) -> bool {
        let mut found = false;
        self.walk(&mut |one| {
            let is_call = match one.kind {
                ExprKind::Call { .. } | ExprKind::CallStatic(_) | ExprKind::CallMethod { .. } => {
                    true
                }
                ExprKind::CallValue { .. } | ExprKind::Rust(_) => true,
                ExprKind::Const(ref one) => one.lazy,
                ExprKind::ClassConst { lazy, .. } => lazy,

                ExprKind::Handled { .. } | ExprKind::Sort(_) => true,
                ExprKind::Builtin { function, .. } => {
                    matches!(function, Function::Print | Function::PrintWith(_) | Function::Input)
                }
                _ => false,
            };

            found |= is_call || one.changed().is_some();
        });
        found
    }

    /// Whether evaluating this value may have an effect or stop the program.
    pub fn may_act_or_stop(&self) -> bool {
        let is_quiet = match &self.kind {
            ExprKind::Int(_)
            | ExprKind::Limit(_)
            | ExprKind::BigInt(..)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_) => true,

            ExprKind::Const(one) => !one.lazy,
            ExprKind::ClassConst { lazy, .. } => !lazy,
            ExprKind::Local(_) | ExprKind::Nothing | ExprKind::Unit | ExprKind::Broken => true,

            ExprKind::Field { .. }
            | ExprKind::Part { .. }
            | ExprKind::Some(_)
            | ExprKind::Known(_)
            | ExprKind::IsNone { .. }
            | ExprKind::IsVariant { .. }
            | ExprKind::IsInstance { .. }
            | ExprKind::Distinct(_)
            | ExprKind::Give(_)
            | ExprKind::View(_)
            | ExprKind::Own(_) => true,

            ExprKind::AsAny(_)
            | ExprKind::Open { .. }
            | ExprKind::Truth(_)
            | ExprKind::Not(_)
            | ExprKind::Logic { .. }
            | ExprKind::Compare { .. }
            | ExprKind::Choice { .. }
            | ExprKind::Tuple(_) => true,

            ExprKind::ToFloat(inner) => inner.ty != Type::BigInt,
            ExprKind::Negate(inner) => inner.ty == Type::Float,
            ExprKind::Builtin { function: Function::Len, args } => {
                !matches!(args[0].ty, Type::Int | Type::BigInt | Type::Sized(_))
            }
            _ => false,
        };
        !is_quiet || self.children().into_iter().any(Expr::may_act_or_stop)
    }
}
