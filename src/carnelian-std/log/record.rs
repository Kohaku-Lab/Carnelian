//! A single line of text with the level, module, message and fields.

use std::fmt::Write;

use crate::Dict;

/// Whether a character could break the line or control the terminal.
fn control(ch: char) -> bool {
    ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')
}

/// Appends text on one line, escaping quotes and backslashes only inside quotes.
fn append(line: &mut String, text: &str, quoted: bool) {
    if quoted {
        line.push('"');
    }

    for ch in text.chars() {
        match ch {
            '\\' | '"' if quoted => {
                line.push('\\');
                line.push(ch);
            }
            '\n' => line.push_str("\\n"),
            '\r' => line.push_str("\\r"),
            '\t' => line.push_str("\\t"),

            ch if ch.is_control() => {
                let _ = write!(line, "\\x{:02X}", ch as u32);
            }
            '\u{2028}' | '\u{2029}' => {
                let _ = write!(line, "\\u{:04X}", ch as u32);
            }
            _ => line.push(ch),
        }
    }

    if quoted {
        line.push('"');
    }
}

/// Appends a field key or value, quoted when empty or containing a separator or escape.
fn field(line: &mut String, value: &str) {
    let special = |ch: char| ch.is_whitespace() || control(ch) || matches!(ch, '=' | '"' | '\\');
    append(line, value, value.is_empty() || value.contains(special));
}

/// The record without its timestamp or terminating newline.
pub(super) fn line(
    label: &str,
    message: &str,
    module: &str,
    fields: &Dict<String, String>,
) -> String {
    let mut text = format!("{label} ");
    append(&mut text, module, false);
    text.push(':');
    if !message.is_empty() || fields.is_empty() {
        text.push(' ');
        append(&mut text, message, false);
    }

    for (key, value) in fields {
        text.push(' ');
        field(&mut text, key);
        text.push('=');
        field(&mut text, value);
    }
    text
}
