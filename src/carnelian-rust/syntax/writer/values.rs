//! Values and operators.

use crate::syntax::tree::{Expr, ExprKind, NEGATE_BINDS};

/// Tighter than any operator.
const TIGHTEST: u8 = u8::MAX;

/// A value beside something that binds as tightly as `around`, in brackets where it needs them.
pub fn value(one: &Expr, around: u8) -> String {
    match &one.kind {
        ExprKind::Int(digits) => digits.clone(),
        ExprKind::Name(name) => name.clone(),

        ExprKind::Negate(inner) => {
            let inner = value(inner, NEGATE_BINDS);
            bracketed(format!("-{inner}"), NEGATE_BINDS, around)
        }
        ExprKind::Binary { op, left, right } => {
            let left = value(left, op.binds());
            let right = value(right, op.binds() + 1);
            bracketed(format!("{left} {} {right}", op.mark()), op.binds(), around)
        }

        ExprKind::Call { callee, args } => {
            let args: Vec<String> = args.iter().map(|one| value(one, 0)).collect();
            format!("{}({})", value(callee, TIGHTEST), args.join(", "))
        }
    }
}

/// `text`, with brackets when what is around it binds tighter than it does.
fn bracketed(text: String, binds: u8, around: u8) -> String {
    if binds < around {
        format!("({text})")
    } else {
        text
    }
}
