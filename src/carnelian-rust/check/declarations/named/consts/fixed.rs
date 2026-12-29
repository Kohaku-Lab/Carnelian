//! Values that are known before the program runs.

use crate::program::Op;
use crate::source::Span;
use crate::syntax::tree::{Expr, ExprKind};
use crate::types::Size;

/// Where a value is not one that can be made before the program runs. `is_const` says which names
/// are known.
pub fn not_fixed(
    value: &Expr,
    is_const: &impl Fn(&str) -> bool,
    is_class: &impl Fn(&str) -> bool,
) -> Option<Span> {
    let is_right = match &value.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Text(_) | ExprKind::Bytes(_) => true,
        ExprKind::Bool(_) | ExprKind::None => true,
        ExprKind::Name(name) => is_const(name),

        // One of an enum, a number of a size, or a set with nothing in it.
        ExprKind::Attribute { of, .. } => return no_name(of),
        ExprKind::Call { callee, args } => {
            let wrong = match &callee.kind {
                ExprKind::Attribute { of, .. } => no_name(of),
                ExprKind::Name(name) if Size::named(name).is_some() || name == "bigint" => None,
                ExprKind::Name(name) if name == "set" && args.is_empty() => None,
                ExprKind::Name(name) if is_class(name) => None,
                _ => Some(callee.span),
            };

            let mut args = args.iter();
            return wrong
                .or_else(|| args.find_map(|arg| not_fixed(&arg.value, is_const, is_class)));
        }

        ExprKind::Negate(_) | ExprKind::Binary { .. } | ExprKind::Not(_) => true,
        ExprKind::List(_) | ExprKind::Tuple(_) => true,
        ExprKind::Set(_) | ExprKind::Dict(_) => true,
        _ => false,
    };

    match is_right {
        true => value.children().into_iter().find_map(|one| not_fixed(one, is_const, is_class)),
        false => Some(value.span),
    }
}

/// Where a value stands, unless it is a name.
fn no_name(value: &Expr) -> Option<Span> {
    (!matches!(value.kind, ExprKind::Name(_))).then_some(value.span)
}

/// The result of an operator for ints, if it fits.
pub fn of_ints(op: Op, left: i64, right: i64) -> Option<i64> {
    let is_past = |rest: i64| rest != 0 && (rest < 0) != (right < 0);

    match op {
        Op::Add => left.checked_add(right),
        Op::Subtract => left.checked_sub(right),
        Op::Multiply => left.checked_mul(right),
        Op::Power => left.checked_pow(u32::try_from(right).ok()?),
        Op::Divide => None,

        // Both go down to the next int, as in Python.
        Op::FloorDivide => {
            let whole = left.checked_div(right)?;
            Some(if is_past(left.checked_rem(right)?) { whole - 1 } else { whole })
        }
        Op::Remainder => {
            let rest = left.checked_rem(right)?;
            Some(if is_past(rest) { rest + right } else { rest })
        }

        Op::Either => Some(left | right),
        Op::Both => Some(left & right),
        Op::Differ => Some(left ^ right),
        Op::Left => {
            let factor = u32::try_from(right).ok().filter(|by| *by < 63).map(|by| 1i64 << by)?;
            left.checked_mul(factor)
        }
        Op::Right => (right >= 0).then(|| left >> right.min(63)),
    }
}

/// The result of an operator for floats, where nobody has to ask how it is rounded.
pub fn of_floats(op: Op, left: f64, right: f64) -> Option<f64> {
    match op {
        Op::Add => Some(left + right),
        Op::Subtract => Some(left - right),
        Op::Multiply => Some(left * right),
        Op::Divide if right != 0.0 => Some(left / right),
        _ => None,
    }
}
