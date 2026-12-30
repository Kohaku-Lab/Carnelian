//! Values that stand between a word such as `match` and its `{`.

use crate::backend::rust::values::value::value;
use crate::lower::forms::Expr;

/// The text of a value before a `{`. Rust would read the `{` of a record as that one, so it gets brackets.
pub fn head(one: &Expr) -> String {
    match one {
        Expr::IsSome { name, value: given } => format!("let Some({name}) = {}", head(given)),
        Expr::IsLet { pattern, value: given } => format!("let {pattern} = {}", head(given)),
        _ if has_open_record(one) => format!("({})", value(one, 0)),
        _ => value(one, 0),
    }
}

/// Whether a value has a record in it that no brackets are around.
fn has_open_record(one: &Expr) -> bool {
    match one {
        Expr::Record { fields, .. } => fields.first().is_some_and(|(field, _)| field != "0"),

        Expr::Borrow(inner) | Expr::BorrowMut(inner) | Expr::Deref(inner) => has_open_record(inner),
        Expr::Not(inner) | Expr::Negate(inner) | Expr::Try(inner) => has_open_record(inner),
        Expr::Cast { value: inner, .. } | Expr::As { value: inner, .. } => has_open_record(inner),
        Expr::Method { on: inner, .. } | Expr::Field { of: inner, .. } => has_open_record(inner),
        Expr::Closure { value: inner, .. } => has_open_record(inner),

        Expr::Binary { left, right, .. } => has_open_record(left) || has_open_record(right),
        Expr::Range { from, to } => {
            has_open_record(from) || to.as_ref().is_some_and(|to| has_open_record(to))
        }
        _ => false,
    }
}
