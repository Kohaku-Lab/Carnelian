//! Zeros before a number.

/// The text of a number with zeros behind its sign, until it is this wide.
pub fn zeros(number: &str, width: usize) -> String {
    let (sign, digits) = number.split_at(usize::from(number.starts_with('-')));
    let width = width.saturating_sub(sign.len());
    format!("{sign}{digits:0>width$}")
}
