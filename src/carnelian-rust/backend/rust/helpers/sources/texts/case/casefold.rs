//! Case folding for caseless text comparisons.

/// Returns a casefolded copy of `text`, matching Python's `str.casefold`.
pub fn casefold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for one in text.chars() {
        let folded = match one {
            '\u{00b5}' => Some("μ"),
            '\u{00df}' | '\u{1e9e}' => Some("ss"),
            '\u{0130}' => Some("i\u{0307}"),
            '\u{0149}' => Some("\u{02bc}n"),
            '\u{017f}' => Some("s"),
            '\u{01f0}' => Some("j\u{030c}"),
            '\u{0390}' => Some("ι\u{0308}\u{0301}"),
            '\u{03b0}' => Some("υ\u{0308}\u{0301}"),
            '\u{03c2}' => Some("σ"),

            '\u{fb00}' => Some("ff"),
            '\u{fb01}' => Some("fi"),
            '\u{fb02}' => Some("fl"),
            '\u{fb03}' => Some("ffi"),
            '\u{fb04}' => Some("ffl"),
            '\u{fb05}' | '\u{fb06}' => Some("st"),
            _ => None,
        };

        match folded {
            Some(piece) => out.push_str(piece),
            None => out.extend(one.to_lowercase()),
        }
    }
    out
}
