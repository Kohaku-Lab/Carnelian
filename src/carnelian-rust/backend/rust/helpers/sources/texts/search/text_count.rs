//! Counting non-overlapping occurrences of a substring.

/// How many non-overlapping times `needle` appears in `text[start:end]`.
pub fn text_count(text: &str, needle: &str, start: i64, end: i64) -> i64 {
    let count = text.chars().count() as i64;
    let end = if end > count { count } else if end < 0 { (end + count).max(0) } else { end };
    let start = if start < 0 { (start + count).max(0) } else { start };
    if start > end {
        return 0;
    }

    let byte = |at: i64| text.char_indices().nth(at as usize).map_or(text.len(), |(at, _)| at);
    text[byte(start)..byte(end)].matches(needle).count() as i64
}
