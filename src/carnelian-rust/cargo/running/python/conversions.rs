//! Check the conversions left in the typed program, regardless of which rule introduced them.

use super::reasons::Checked;
use crate::program::{Expr, ExprKind as E};
use crate::types::builtins::Function as F;
use crate::types::Type;

/// Only an immediate arithmetic or comparison operand may implicitly become a float.
/// Visit the original operand as usual: nested calls do not inherit that permission.
pub(super) fn children(value: &Expr) -> Checked<Vec<&Expr>> {
    match &value.kind {
        E::Arithmetic { left, right, .. } | E::Compare { left, right, .. } => {
            return Ok(vec![operand(left), operand(right)]);
        }
        E::ToFloat(_) => {
            return Err((
                value.span,
                "implicit conversion from int to float could change the result",
            ))
        }
        E::Builtin { function, args } => builtin(value, *function, args)?,

        // Some/Known wrap and unwrap the very same Python value. Truth is a condition,
        // not an integer conversion. Widened preserves the value or clamps an index bound.
        E::Some(_) | E::Known(_) | E::Nothing | E::Truth(_) | E::Widened(_) => {}
        // Do not admit fixed-width, user-defined or erased representations by accident.
        E::Narrowed(_) | E::Distinct(_) | E::AsAny(_) | E::Open { .. } | E::Variant { .. } => {
            return Err((value.span, "this conversion has no equivalent Python type"));
        }

        // These construct collections, not casts of a whole collection. Inspect each
        // element, including a comprehension's element and every entry's default.
        E::List(_) | E::Tuple(_) | E::Set(_) | E::Dict(_) | E::Fixed(_) => {}
        E::Spread(_) | E::Options { .. } | E::Repeat { .. } | E::Join { .. } => {}
        E::Comprehension(_) | E::DictComprehension(_) | E::SetComprehension(_) => {}

        E::Local(_) | E::Const(_) | E::ClassConst { .. } => {}
        E::Int(_) | E::BigInt(..) | E::Limit(_) | E::Float(_) => {}
        E::Bytes(_) | E::Text(_) | E::Bool(_) | E::Unit => {}
        E::Hold { .. } | E::Acquire { .. } => {}
        E::Lend(_) | E::Give(_) | E::View(_) | E::Own(_) => {}

        E::Negate(_) | E::Not(_) | E::Logic { .. } | E::Choice { .. } => {}
        E::IsNone { .. } | E::IsVariant { .. } | E::IsInstance { .. } => {}
        E::Index { .. } | E::Slice { .. } | E::Field { .. } | E::Part { .. } => {}
        E::Entry { .. } | E::Contains { .. } | E::Test(_) => {}
        E::Sort(_) | E::Sorted(_) | E::Best(_) | E::Format(_) => {}

        E::Call { .. } | E::CallStatic(_) | E::CallValue { .. } | E::CallMethod { .. } => {}
        E::Closure(_) | E::Iterate(..) | E::Rust(_) | E::Feed { .. } => {}
        E::Make { .. } | E::Fields { .. } | E::Method { .. } => {}
        E::Fallback { .. } | E::Handled { .. } | E::Broken => {}
    }
    Ok(value.children())
}

/// Peel precisely one promotion, not wrappers inside the operand.
fn operand(value: &Expr) -> &Expr {
    if let E::ToFloat(inner) = &value.kind {
        inner
    } else {
        value
    }
}

/// Explicit float() is a builtin, not ToFloat. Int and BigInt use checked machine
/// positions or an exact widening; either the integer is unchanged or the call stops.
fn builtin(value: &Expr, function: F, args: &[Expr]) -> Checked {
    match function {
        F::Float | F::Int | F::BigInt | F::Bool | F::Bytes => {}
        F::Sum => seeded(args)?,

        F::Input
        | F::Print
        | F::PrintWith(_)
        | F::Hash
        | F::ReadBytes
        | F::ReadText
        | F::WriteBytes
        | F::WriteText => return Err((value.span, "this builtin requires Python")),

        F::Str | F::Repr | F::List => {
            if args.iter().any(|arg| arg.ty.has(&|ty| matches!(ty, Type::Set(_)))) {
                return Err((value.span, "the result could depend on set iteration order"));
            }
        }

        F::Abs | F::Divmod | F::Max | F::Min | F::Pow | F::Round => {}
        F::Base(_) | F::Chr | F::Ord | F::IsInstance | F::Len => {}
        F::Clone | F::CloneRound | F::CloneKind => {}
        F::Dict | F::FromKeys | F::Set | F::Sorted => {}
        F::All | F::Any | F::Enumerate | F::Filter | F::Map | F::Reversed | F::Zip => {}
        F::Range | F::InRange { .. } => {}
    }
    Ok(())
}

/// The checker represents two-argument sum by the seed and a comprehension of summands.
/// Inspect their types before numeric promotion, including for an empty runtime sequence.
fn seeded(args: &[Expr]) -> Checked {
    let [items, start] = args else { return Ok(()) };
    let E::Comprehension(input) = &items.kind else {
        return Err((items.span, "unknown sum item type"));
    };
    let float = |one: &Expr| operand(one).ty == Type::Float;
    if float(&input.element) != float(start) {
        return Err((start.span, "sum needs matching item and start types"));
    }
    Ok(())
}
