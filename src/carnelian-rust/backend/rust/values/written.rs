//! Rust that stands written out, with values in it.

use crate::backend::rust::values::value::value;
use crate::form::rust::Expr;

/// How tightly a value has to bind beside a sign or before a dot.
const TIGHT: u8 = 40;

/// The parts one behind the other. A value gets brackets unless those of a call are around it already.
pub fn written(parts: &[Result<String, Expr>], around: u8) -> String {
    let mut text = String::new();
    for (at, part) in parts.iter().enumerate() {
        match part {
            Ok(rust) => text.push_str(rust),
            Err(Expr::Line(None)) => {
                // Nobody asked where this is, so that the comma goes, too.
                text.truncate(text.trim_end().trim_end_matches(',').len());
            }

            Err(one) => {
                let is_first =
                    text.is_empty() || text.ends_with(['(', '[', '{']) || text.ends_with(", ");
                let behind = parts.get(at + 1).and_then(|next| next.as_ref().ok());

                let is_last = behind.is_none_or(|next| next.starts_with([',', ')', ']', '}']));
                let subject =
                    text.ends_with("match ") && behind.is_some_and(|next| next.starts_with(" {"));
                // The parameters of a closure end right before its body, unlike `a | ` and `a || `.
                let ahead = text.strip_suffix("| ").filter(|_| behind.is_none());
                let body = ahead.is_some_and(|ahead| !ahead.ends_with([' ', '|']));

                let plain = is_first && is_last || subject || body;
                text.push_str(&value(one, if plain { 0 } else { TIGHT }));
            }
        }
    }

    if around > 0 {
        return if is_loose(&text) { format!("({text})") } else { text };
    }

    // Only brackets in the template can enclose it. A hole may contain arbitrary Rust literals.
    if text.starts_with('(') && text.ends_with(')') {
        let shape = parts.iter().map(|part| part.as_deref().unwrap_or("_")).collect::<String>();
        if unwrapped(&shape) != shape {
            return text[1..text.len() - 1].to_owned();
        }
    }
    text
}

/// A text without brackets that are around all of it. A tuple keeps its own.
fn unwrapped(text: &str) -> &str {
    let Some(inner) = text.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) else {
        return text;
    };

    let (mut depth, mut in_text, mut last) = (0, false, ' ');
    for one in inner.chars() {
        match one {
            '"' if last != '\\' => in_text = !in_text,
            _ if in_text => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return text,
            _ => {}
        }

        if depth < 0 {
            return text;
        }
        last = one;
    }

    if inner.is_empty() {
        text
    } else {
        inner
    }
}

/// Whether something in the text binds less than a call does: a sign with a space beside it, or one in front.
fn is_loose(text: &str) -> bool {
    let mut depth = 0;
    let mut in_text = false;
    let mut last = ' ';

    for one in text.chars() {
        match one {
            '"' if last != '\\' => in_text = !in_text,
            _ if in_text => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ' ' if depth == 0 => return true,
            _ => {}
        }

        last = one;
    }
    text.starts_with(['-', '&', '*', '!'])
}
