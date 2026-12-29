//! Suffixes removed from a text.

/// The text without a trailing suffix, once.
pub fn remove_suffix<'a>(text: &'a str, suffix: &str) -> &'a str {
    text.strip_suffix(suffix).unwrap_or(text)
}
