//! Characters of a text by position.

/// One character of a text, counted from the end when `at` is negative, or a stop naming the line.
pub fn char_at(text: &str, at: i64, line: u32) -> &str {
    let count = text.chars().count() as i64;
    let place = if at < 0 { at + count } else { at };
    let found = usize::try_from(place).ok().and_then(|place| text.char_indices().nth(place));

    match found {
        Some((start, one)) => &text[start..start + one.len_utf8()],
        None => panic!("{FILE}:{line}: there is no character {at} in a str of {count}"),
    }
}
