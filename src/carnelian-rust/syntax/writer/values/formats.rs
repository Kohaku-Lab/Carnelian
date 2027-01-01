//! Texts with values in them.

use crate::syntax::tree::FormatPart;
use crate::syntax::writer::values::value::{escaped, value};

/// A formatted text or a template.
pub fn formatted(prefix: char, parts: &[FormatPart]) -> String {
    let inner: String = parts
        .iter()
        .map(|part| match part {
            FormatPart::Text(text) => escaped(text).replace('{', "{{").replace('}', "}}"),
            FormatPart::Value { value: one, debug, conversion, spec, sizes } => {
                let mark = conversion.map_or(String::new(), |c| format!("!{c}"));
                let mut spec = spec.as_ref().map_or(String::new(), |s| format!(":{s}"));

                if !sizes.is_empty() {
                    let mut pieces = spec.split("{}");
                    let mut text = pieces.next().unwrap_or_default().to_owned();
                    for (size, after) in sizes.iter().zip(pieces) {
                        text += &format!("{{{}}}{after}", value(size, 1));
                    }
                    spec = text;
                }

                let one = debug.clone().unwrap_or_else(|| value(one, 1));

                // Two braces side by side would be one that stands for itself.
                let space = if one.starts_with('{') { " " } else { "" };
                format!("{{{space}{one}{mark}{spec}}}")
            }
        })
        .collect();

    format!("{prefix}\"{inner}\"")
}
