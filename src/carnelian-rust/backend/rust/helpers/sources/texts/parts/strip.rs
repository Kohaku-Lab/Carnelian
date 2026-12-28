//! Space around texts.

/// A text without the space at both ends.
pub fn strip(text: &str) -> &str {
    text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
}
