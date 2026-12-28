//! Any value.

use crate::syntax::tree::{Arg, Expr, ExprKind, Lambda, Op, NEGATE_BINDS};
use crate::syntax::writer::values::collections::{
    comprehension, dict, dict_comprehension, list, slice,
};
use crate::syntax::writer::values::formats::formatted;
use crate::syntax::writer::values::logic::logic;

/// Tighter than any operator.
pub const TIGHTEST: u8 = u8::MAX;

/// A value beside something that binds as tightly as `around`, in brackets where it needs them.
pub fn value(one: &Expr, around: u8) -> String {
    match &one.kind {
        ExprKind::Int(digits) | ExprKind::Float(digits) => digits.clone(),
        ExprKind::Text(text) => quoted(text),
        ExprKind::None => "None".to_owned(),
        ExprKind::Bool(true) => "True".to_owned(),
        ExprKind::Bool(false) => "False".to_owned(),
        ExprKind::Name(name) => name.clone(),

        ExprKind::Negate(inner) => {
            let inner = value(inner, NEGATE_BINDS);
            bracketed(format!("-{inner}"), NEGATE_BINDS, around)
        }

        ExprKind::Binary { op, left, right } => {
            // A power belongs to what is behind it first, everything else to what is before it.
            let (before, behind) = match op {
                Op::Power => (op.binds() + 1, NEGATE_BINDS),
                _ => (op.binds(), op.binds() + 1),
            };
            let (left, right) = (value(left, before), value(right, behind));
            bracketed(format!("{left} {} {right}", op.mark()), op.binds(), around)
        }
        ExprKind::Lambda(one) => bracketed(lambda(one), 0, around),

        ExprKind::Call { callee, args } => {
            let args: Vec<String> = args.iter().map(arg).collect();
            format!("{}({})", value(callee, TIGHTEST), args.join(", "))
        }
        ExprKind::Attribute { of, name } => format!("{}.{}", value(of, TIGHTEST), name.text),
        ExprKind::Index { of, at } => format!("{}[{}]", value(of, TIGHTEST), value(at, 0)),

        ExprKind::Not(_)
        | ExprKind::Logic { .. }
        | ExprKind::Compare { .. }
        | ExprKind::IsNone { .. }
        | ExprKind::Choice { .. }
        | ExprKind::Rescue { .. } => logic(one, around),

        ExprKind::Slice { of, from, to } => slice(of, from.as_deref(), to.as_deref()),
        ExprKind::List(items) => list(items),
        ExprKind::Dict(entries) => dict(entries),
        ExprKind::Comprehension(one) => format!("[{}]", comprehension(one)),
        ExprKind::Generator(one) => comprehension(one),
        ExprKind::DictComprehension(one) => dict_comprehension(one),
        ExprKind::Format(parts) => formatted(parts),
    }
}

/// An argument, with its name if it has one.
fn arg(one: &Arg) -> String {
    match &one.name {
        Some(name) => format!("{}={}", name.text, value(&one.value, 0)),
        None => value(&one.value, 0),
    }
}

/// A `lambda`.
fn lambda(one: &Lambda) -> String {
    let params: Vec<&str> = one.params.iter().map(|name| name.text.as_str()).collect();
    let space = if params.is_empty() { "" } else { " " };

    format!("lambda{space}{}: {}", params.join(", "), value(&one.value, 0))
}

/// A text in double quotes.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", escaped(text))
}

/// A text with an escape for each character that cannot stand in one.
pub fn escaped(text: &str) -> String {
    text.chars()
        .map(|one| match one {
            '\n' => "\\n".to_owned(),
            '\t' => "\\t".to_owned(),
            '\r' => "\\r".to_owned(),
            '\0' => "\\0".to_owned(),
            '\\' | '"' => format!("\\{one}"),
            _ => one.to_string(),
        })
        .collect()
}

/// `text`, with brackets when what is around it binds tighter than it does.
pub fn bracketed(text: String, binds: u8, around: u8) -> String {
    if binds < around {
        format!("({text})")
    } else {
        text
    }
}
