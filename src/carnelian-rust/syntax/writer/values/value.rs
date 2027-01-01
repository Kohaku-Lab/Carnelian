//! Any value.

use crate::syntax::tree::{Arg, Expr, ExprKind, Lambda, Op, UNARY_BINDS};
use crate::syntax::writer::values::collections::{
    comprehension, dict, dict_comprehension, expanded, list, slice, with_commas,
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
        ExprKind::Bytes(bytes) => bytes_text(bytes),
        ExprKind::None => "None".to_owned(),
        ExprKind::Bool(true) => "True".to_owned(),
        ExprKind::Bool(false) => "False".to_owned(),
        ExprKind::Name(name) => name.clone(),
        ExprKind::Unpacked { dict, value: given } => unpacked(*dict, given),
        ExprKind::Bind { name, value: given } => format!("({} := {})", name.text, value(given, 0)),

        ExprKind::Await(inner) => {
            bracketed(format!("await {}", value(inner, TIGHTEST)), TIGHTEST - 1, around)
        }
        ExprKind::Unary(op, inner) => unary(op.mark(), inner, around),

        ExprKind::Binary { op, left, right } => binary(*op, left, right, around),
        ExprKind::Lambda(one) => bracketed(lambda(one), 0, around),

        ExprKind::Call { callee, args } => call(callee, args),
        ExprKind::Attribute { of, name } => format!("{}.{}", value(of, TIGHTEST), name.text),
        ExprKind::Index { of, at } => format!("{}[{}]", value(of, TIGHTEST), value(at, 0)),

        ExprKind::Not(_)
        | ExprKind::Logic { .. }
        | ExprKind::Compare { .. }
        | ExprKind::IsNone { .. }
        | ExprKind::Choice { .. }
        | ExprKind::Rescue { .. } => logic(one, around),

        ExprKind::Slice { of, from, to, step } => {
            slice(of, from.as_deref(), to.as_deref(), step.as_deref())
        }
        ExprKind::List(items) => list(items),
        ExprKind::Expanded { dict, parts } => expanded(*dict, parts),
        ExprKind::Set(items) => format!("{{{}}}", with_commas(items)),
        ExprKind::Tuple(items) if items.len() == 1 => format!("({},)", with_commas(items)),
        ExprKind::Tuple(items) => format!("({})", with_commas(items)),

        ExprKind::SetComprehension(one) => format!("{{{}}}", comprehension(one)),
        ExprKind::Dict(entries) => dict(entries),
        ExprKind::Comprehension(one) => format!("[{}]", comprehension(one)),
        ExprKind::Generator(one) => format!("({})", comprehension(one)),
        ExprKind::DictComprehension(one) => dict_comprehension(one),
        ExprKind::Format(parts) => formatted('f', parts),
        ExprKind::Template(parts) => formatted('t', parts),
    }
}

/// A call shares its parentheses with a sole generator argument.
fn call(callee: &Expr, args: &[Arg]) -> String {
    let args = match args {
        [Arg { name: None, value: Expr { kind: ExprKind::Generator(one), .. } }] => {
            comprehension(one)
        }
        _ => args.iter().map(arg).collect::<Vec<_>>().join(", "),
    };
    format!("{}({})", value(callee, TIGHTEST), args)
}

/// A unary operator before an expression.
fn unary(mark: &str, inner: &Expr, around: u8) -> String {
    let inner = value(inner, UNARY_BINDS);
    bracketed(format!("{mark}{inner}"), UNARY_BINDS, around)
}

/// `left op right`, in brackets where it needs them.
fn binary(op: Op, left: &Expr, right: &Expr, around: u8) -> String {
    // A power belongs to what is behind it first, everything else to what is before it.
    let (before, behind) = match op {
        Op::Power => (op.binds() + 1, UNARY_BINDS),
        _ => (op.binds(), op.binds() + 1),
    };
    let (left, right) = (value(left, before), value(right, behind));
    bracketed(format!("{left} {} {right}", op.mark()), op.binds(), around)
}

/// A value that stands alone, where a tuple needs no brackets.
pub fn bare(one: &Expr) -> String {
    match &one.kind {
        ExprKind::Tuple(items) if items.len() > 1 => with_commas(items),
        _ => value(one, 0),
    }
}

/// Bytes, with an escape for each that is no plain character.
fn bytes_text(bytes: &[u8]) -> String {
    let text = bytes.iter().map(|one| match one {
        b'\\' | b'"' => format!("\\{}", char::from(*one)),
        b' '..=b'~' => char::from(*one).to_string(),
        _ => format!("\\x{one:02x}"),
    });
    format!("b\"{}\"", text.collect::<String>())
}

/// An iterable or dictionary that supplies arguments.
fn unpacked(dict: bool, given: &Expr) -> String {
    let stars = if dict { "**" } else { "*" };
    format!("{stars}{}", value(given, 0))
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
    let mut params = Vec::new();
    let mut starred = false;
    for param in &one.params {
        if param.passing == crate::syntax::tree::Passing::Keyword && !starred {
            params.push("*".into());
        }
        starred |= param.passing != crate::syntax::tree::Passing::Either;
        params.push(crate::syntax::write_param(param));
    }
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
