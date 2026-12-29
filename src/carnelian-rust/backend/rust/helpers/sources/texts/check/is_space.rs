//! Checking whether a text consists solely of whitespace characters.

/// Whether a non-empty text has only whitespace characters, matching Python's `str.isspace`.
pub fn is_space(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|one| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
}
