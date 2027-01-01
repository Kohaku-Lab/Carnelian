//! What is true, choices, and what to do when a value cannot be had.

use crate::syntax::tree::{Expr, ExprKind, Logic, Rescue};
use crate::syntax::writer::values::value::{bracketed, value, TIGHTEST};

/// How tightly `a if b else c` binds, on the scale of `Op::binds`.
const CHOICE: u8 = 1;
/// How tightly `or` binds.
const OR: u8 = 2;
/// How tightly `and` binds.
const AND: u8 = 3;
/// How tightly `not` binds.
const NOT: u8 = 4;
/// How tightly a comparison binds.
const COMPARE: u8 = 5;
/// How tightly what is compared has to bind.
const COMPARED: u8 = 6;

/// One of these values, in brackets where `around` needs them.
pub fn logic(one: &Expr, around: u8) -> String {
    match &one.kind {
        ExprKind::Not(inner) => bracketed(format!("not {}", value(inner, NOT)), NOT, around),
        ExprKind::Logic { op, left, right } => {
            let (word, binds) = match op {
                Logic::And => ("and", AND),
                Logic::Or => ("or", OR),
            };
            let (left, right) = (value(left, binds), value(right, binds + 1));
            bracketed(format!("{left} {word} {right}"), binds, around)
        }

        ExprKind::Compare { first, rest } => {
            let rest: String = rest
                .iter()
                .map(|(comparison, one)| format!(" {} {}", comparison.mark(), value(one, COMPARED)))
                .collect();
            bracketed(format!("{}{rest}", value(first, COMPARED)), COMPARE, around)
        }

        ExprKind::IsNone { of, is_not } => {
            let word = if *is_not { "is not" } else { "is" };
            bracketed(format!("{} {word} None", value(of, COMPARED)), COMPARE, around)
        }

        ExprKind::Choice { condition, yes, no } => {
            let (condition, yes) = (value(condition, OR), value(yes, OR));
            bracketed(format!("{yes} if {condition} else {}", value(no, CHOICE)), CHOICE, around)
        }

        ExprKind::Rescue { value: tried, how } => {
            let how = match how {
                Rescue::Pass => "or raise".to_owned(),
                Rescue::Other(error) => format!("or raise {}", value(error, TIGHTEST)),
                Rescue::Stop => "or stop".to_owned(),
                Rescue::Fallback(None) => "fallback pass".to_owned(),
                Rescue::Fallback(Some(other)) => format!("fallback {}", value(other, CHOICE)),
            };

            let left = value(tried, u8::from(matches!(tried.kind, ExprKind::Lambda(_))));
            bracketed(format!("{left} {how}"), 0, around)
        }
        _ => value(one, around),
    }
}
