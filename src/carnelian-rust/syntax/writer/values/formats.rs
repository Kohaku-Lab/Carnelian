//! Texts with values in them.

use crate::syntax::tree::FormatPart;
use crate::syntax::writer::values::value::{escaped, value};

/// `f"..."`.
pub fn formatted(parts: &[FormatPart]) -> String {
    let inner: String = parts
        .iter()
        .map(|part| match part {
            FormatPart::Text(text) => escaped(text).replace('{', "{{").replace('}', "}}"),
            FormatPart::Value { value: one, spec } => {
                let mark = if spec.is_empty() { "" } else { ":" };
                let one = value(one, 1);

                // Two braces side by side would be one that stands for itself.
                let space = if one.starts_with('{') { " " } else { "" };
                format!("{{{space}{one}{mark}{spec}}}")
            }
        })
        .collect();

    format!("f\"{inner}\"")
}
