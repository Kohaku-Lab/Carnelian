//! A bounded number of replacements in a text.

/// Replaces non-overlapping occurrences from the left. Negative counts have no limit.
pub fn replace_n(text: &str, old: &str, new: &str, count: i64) -> String {
    text.replacen(old, new, usize::try_from(count).unwrap_or(usize::MAX))
}
