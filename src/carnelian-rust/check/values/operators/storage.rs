//! Arithmetic that can be written back once, at the width of its operands.

use crate::program::{Expr, ExprKind};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

/// Narrows the completed calculation, never an intermediate result.
pub(in crate::check::values) fn write_number(value: Expr, size: Size) -> Expr {
    if value.ty != *Type::Sized(size).widened() || source(&value, size) != Some(true) {
        return value;
    }
    at_width(value, size)
}

/// The destination of a quotient and remainder before their operands get temporary names.
pub(in crate::check::values) fn pair_width(
    a: &Expr,
    b: &Expr,
    wanted: Option<&Type>,
) -> Option<Size> {
    let Type::Tuple(parts) = wanted? else { return None };
    let [Type::Sized(size), Type::Sized(other)] = parts.as_slice() else { return None };
    (*size == *other && (source(a, *size)? | source(b, *size)?)).then_some(*size)
}

/// A checked write to the specified width.
pub(in crate::check::values) fn at_width(value: Expr, size: Size) -> Expr {
    let span = value.span;
    Expr { kind: ExprKind::Narrowed(Box::new(value)), ty: Type::Sized(size), span }
}

/// `Some(true)` includes the destination width, `Some(false)` only exact literals.
/// A variable or call at another width disqualifies the entire expression.
fn source(value: &Expr, size: Size) -> Option<bool> {
    match &value.kind {
        ExprKind::Widened(inner) => (inner.ty == Type::Sized(size)).then_some(true),
        ExprKind::Int(n) if exact_int(*n, size) => Some(false),
        ExprKind::Float(n) if exact_float(*n, size) => Some(false),
        ExprKind::ToFloat(inner) | ExprKind::Negate(inner) => source(inner, size),
        ExprKind::Arithmetic { left, right, .. } => {
            Some(source(left, size)? | source(right, size)?)
        }

        ExprKind::Builtin { function, args } => match (function, args.as_slice()) {
            (Function::Abs, [x]) | (Function::Round, [x, _]) => source(x, size),
            (Function::Pow, _) => sources(args, size),
            (Function::Sum, [items]) => match &items.kind {
                ExprKind::Comprehension(one) => source(&one.element, size),
                ExprKind::List(items) => sources(items, size),
                _ => None,
            },
            _ => None,
        },

        _ => None,
    }
}

/// At least one operand must have the destination width and all must be compatible.
fn sources(items: &[Expr], size: Size) -> Option<bool> {
    items.iter().try_fold(false, |any, item| Some(any | source(item, size)?))
}

/// Integer literals may lose bits even when the destination has a wide enough exponent.
fn exact_int(n: i64, size: Size) -> bool {
    match size {
        Size::F32 => n as f32 as i128 == i128::from(n),
        Size::F64 => n as f64 as i128 == i128::from(n),
        _ => size.holds(n),
    }
}

/// The parsed literal must survive a round trip through the destination format.
fn exact_float(n: f64, size: Size) -> bool {
    size == Size::F64 || size == Size::F32 && f64::from(n as f32) == n
}
