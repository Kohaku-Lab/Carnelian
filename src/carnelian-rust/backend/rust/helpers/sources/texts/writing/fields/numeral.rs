//! The sign, base prefix and leading zeros of a number.

/// Pads the digits, leaving the sign and prefix at the front.
pub fn numeral(text: &str, sign: &str, prefix: &str, width: usize) -> String {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => (sign, text),
    };
    let width = width.saturating_sub(sign.len() + prefix.len());
    format!("{sign}{prefix}{digits:0>width$}")
}
