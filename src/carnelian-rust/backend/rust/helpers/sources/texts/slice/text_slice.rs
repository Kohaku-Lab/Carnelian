//! Stretches of characters from a text.

/// The characters from `from` up to `to`, counted from the end when negative.
pub fn text_slice(text: &str, from: i64, to: i64) -> &str {
    let count = text.chars().count() as i64;
    let place = |at: i64| {
        let at = if at < 0 { at + count } else { at };
        at.clamp(0, count) as usize
    };

    let (start, end) = (place(from), place(to));
    if start >= end {
        return "";
    }
    let byte = |at: usize| text.char_indices().nth(at).map_or(text.len(), |(byte, _)| byte);
    &text[byte(start)..byte(end)]
}
