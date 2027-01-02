//! Values that stand between a word such as `match` and its `{`.

use crate::backend::rust::values::value::value;
use crate::form::rust::Expr;

/// The text of a value before a `{`. Rust would read the `{` of a record as that one, so the record gets brackets.
pub fn head(one: &Expr) -> String {
    match one {
        Expr::IsSome { name, value: given } => format!("let Some({name}) = {}", head(given)),
        Expr::IsLet { pattern, value: given } => format!("let {pattern} = {}", head(given)),
        _ => {
            let mut one = one.clone();
            close(&mut one);
            value(&one, 0)
        }
    }
}

/// Puts brackets around each record in a value that nothing else is around.
fn close(one: &mut Expr) {
    match one {
        Expr::Record { fields, .. } => {
            if fields.first().is_some_and(|(field, _)| field != "0") {
                *one = Expr::Name(format!("({})", value(one, 0)));
            }
        }

        Expr::Borrow(inner) | Expr::BorrowMut(inner) | Expr::Deref(inner) => close(inner),
        Expr::Not(inner) | Expr::Negate(inner) | Expr::Return(inner) => close(inner),
        Expr::Await(inner) | Expr::Try(inner) => close(inner),
        Expr::Cast { value: inner, .. } | Expr::As { value: inner, .. } => close(inner),
        Expr::IsSome { value: inner, .. } | Expr::IsLet { value: inner, .. } => close(inner),
        Expr::Method { on: inner, .. } | Expr::Field { of: inner, .. } => close(inner),
        Expr::Closure { value: inner, .. } | Expr::Stored { function: inner, .. } => close(inner),
        Expr::Leave { value: inner, .. } => inner.iter_mut().for_each(|inner| close(inner)),

        Expr::Binary { left, right, .. } => {
            close(left);
            close(right);
        }
        Expr::Range { from, to } => {
            close(from);
            to.iter_mut().for_each(|to| close(to));
        }
        Expr::Written(parts) => close_written(parts),

        // Nothing in these, or brackets or braces around all that is.
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) | Expr::Bytes(_) => {}
        Expr::Name(_) | Expr::Line(_) | Expr::Unit => {}
        Expr::NoItems | Expr::NoItemsOf(_) | Expr::Items(_) | Expr::Filled { .. } => {}
        Expr::NoEntries | Expr::NoEntriesOf(_) | Expr::Entries(_) => {}
        Expr::NoMembers | Expr::NoMembersOf(_) | Expr::Members(_) => {}
        Expr::Array(_) | Expr::Tuple(_) | Expr::Format { .. } | Expr::Assert { .. } => {}
        Expr::Call { .. } | Expr::Invoke { .. } | Expr::Help { .. } | Expr::HelpAs { .. } => {}
        Expr::Matches { .. } | Expr::Function { .. } | Expr::Labelled { .. } => {}

        // These have a `{` of their own, before which the value is closed already.
        Expr::Payload { .. } | Expr::OrLeave { .. } | Expr::Choose { .. } => {}
        Expr::Block { .. } => {}
    }
}

/// The same for the values in Rust that stands written out, where none of its own brackets is open.
fn close_written(parts: &mut [Result<String, Expr>]) {
    let (mut deep, mut in_text, mut last) = (0, false, ' ');
    for part in parts {
        let text = match part {
            Ok(text) => text,
            Err(value) => {
                if deep == 0 {
                    close(value);
                }
                continue;
            }
        };

        for one in text.chars() {
            match one {
                '"' if last != '\\' => in_text = !in_text,
                _ if in_text => {}
                '(' | '[' | '{' => deep += 1,
                ')' | ']' | '}' => deep -= 1,
                _ => {}
            }
            last = one;
        }
    }
}
