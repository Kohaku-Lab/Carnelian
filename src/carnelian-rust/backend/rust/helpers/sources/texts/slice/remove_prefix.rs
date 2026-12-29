//! Prefixes removed from a text.

/// The text without a leading prefix, once.
pub fn remove_prefix<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.strip_prefix(prefix).unwrap_or(text)
}
