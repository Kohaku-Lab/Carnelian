//! Checking whether a text consists solely of digits.

/// Whether a non-empty text has only Unicode digit characters.
pub fn is_digit(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|one| {
            one.is_ascii_digit()
                || (one.is_numeric()
                    && !matches!(one, '\u{00bc}'..='\u{00be}' | '\u{2150}'..='\u{218b}'))
        })
}
