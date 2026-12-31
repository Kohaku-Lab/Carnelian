//! Texts with values in them.

use crate::syntax::tree::FormatPart;
use crate::syntax::writer::values::value::{escaped, value};

/// A formatted text or a template.
pub fn formatted(prefix: char, parts: &[FormatPart]) -> String {
    let inner: String = parts
        .iter()
        .map(|part| match part {
            FormatPart::Text(text) => escaped(text).replace('{', "{{").replace('}', "}}"),
            FormatPart::Value { value: one, debug, repr, spec } => {
                let mark = if *repr { "!r" } else { "" };
                let spec = spec.as_ref().map_or(String::new(), |s| format!(":{s}"));
                let one = debug.clone().unwrap_or_else(|| value(one, 1));

                // Two braces side by side would be one that stands for itself.
                let space = if one.starts_with('{') { " " } else { "" };
                format!("{{{space}{one}{mark}{spec}}}")
            }
        })
        .collect();

    format!("{prefix}\"{inner}\"")
}
