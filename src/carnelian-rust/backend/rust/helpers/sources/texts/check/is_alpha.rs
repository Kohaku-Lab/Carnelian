//! Checking whether a text consists solely of alphabetic characters.

/// Whether a non-empty text has only Unicode alphabetic characters (excluding letter numerals).
pub fn is_alpha(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|one| one.is_alphabetic() && !one.is_numeric())
}
