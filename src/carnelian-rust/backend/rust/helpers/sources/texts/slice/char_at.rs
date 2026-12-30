//! Characters of a text by position.

/// One character of a text, counted from the end when `at` is negative, or a stop naming the line.
pub fn char_at(text: &str, at: i64, line: u32) -> &str {
    if at >= 0 {
        if let Ok(place) = usize::try_from(at) {
            if place < text.len() && text.as_bytes()[..place + 1].is_ascii() {
                return &text[place..place + 1];
            }
            if let Some((start, one)) = text.char_indices().nth(place) {
                return &text[start..start + one.len_utf8()];
            }
        }
        let count = text.chars().count();
        panic!("{FILE}:{line}: there is no character {at} in a str of {count}");
    }

    if text.is_ascii() {
        let count = text.len() as i64;
        if let Some(place) = at.checked_add(count).and_then(|place| usize::try_from(place).ok()) {
            return &text[place..place + 1];
        }
        panic!("{FILE}:{line}: there is no character {at} in a str of {count}");
    }

    let count = text.chars().count() as i64;
    let found = at
        .checked_add(count)
        .and_then(|place| usize::try_from(place).ok())
        .and_then(|place| text.char_indices().nth(place));
    match found {
        Some((start, one)) => &text[start..start + one.len_utf8()],
        None => panic!("{FILE}:{line}: there is no character {at} in a str of {count}"),
    }
}
