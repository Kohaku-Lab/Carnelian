//! Whether evaluating a value may have an effect or stop the program.

use crate::program::{Expr, ExprKind};
use crate::types::builtins::Function;
use crate::types::Type;

impl Expr {
    /// Whether working it out may do more than give a value, or take long.
    pub fn does_something(&self) -> bool {
        let mut found = false;
        self.walk(&mut |one| {
            let is_call = match one.kind {
                ExprKind::Call { .. } | ExprKind::CallStatic(_) | ExprKind::CallMethod { .. } => {
                    true
                }
                ExprKind::CallValue { .. } | ExprKind::Rust(_) => true,

                ExprKind::Handled { .. } | ExprKind::Leave(..) | ExprKind::Sort(_) => true,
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
            | ExprKind::BigInt(..)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_) => true,

            ExprKind::Const(_)
            | ExprKind::ClassConst { .. }
            | ExprKind::Local(_)
            | ExprKind::Nothing
            | ExprKind::Unit
            | ExprKind::Broken => true,

            ExprKind::Field { .. }
            | ExprKind::Part { .. }
            | ExprKind::Some(_)
            | ExprKind::Known(_)
            | ExprKind::IsNone { .. }
            | ExprKind::IsVariant { .. }
            | ExprKind::IsInstance { .. }
            | ExprKind::Distinct(_)
            | ExprKind::Give(_) => true,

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
            ExprKind::Builtin { function: Function::Len, .. } => true,
            _ => false,
        };
        !is_quiet || self.children().into_iter().any(Expr::may_act_or_stop)
    }
}
