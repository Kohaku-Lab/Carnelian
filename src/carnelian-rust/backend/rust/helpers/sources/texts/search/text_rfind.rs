//! Searching backwards for a substring by character index.

/// The character index of the last occurrence of `needle` in `text[start:end]`, or `-1`.
pub fn text_rfind(text: &str, needle: &str, start: i64, end: i64) -> i64 {
    let count = text.chars().count() as i64;
    let end = if end > count { count } else if end < 0 { (end + count).max(0) } else { end };
    let start = if start < 0 { (start + count).max(0) } else { start };
    if start > end {
        return -1;
    }

    let byte = |at: i64| text.char_indices().nth(at as usize).map_or(text.len(), |(at, _)| at);
    let slice = &text[byte(start)..byte(end)];
    match slice.rfind(needle) {
        Some(at) => start + slice[..at].chars().count() as i64,
        None => -1,
    }
}
