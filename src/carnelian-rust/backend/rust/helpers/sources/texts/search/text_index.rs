//! Required substring lookup by character index.

/// The character index of `needle` in `text[start:end]`, or a stop naming the line.
pub fn text_index(text: &str, needle: &str, start: i64, end: i64, line: u32) -> i64 {
    let found = text_find(text, needle, start, end);
    if found < 0 {
        panic!("{FILE}:{line}: substring {needle:?} not found");
    }
    found
}
