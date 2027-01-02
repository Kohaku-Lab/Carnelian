//! Going through a text.

/// The characters of a text, each as a part of it.
pub fn chars(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.char_indices().map(move |(at, one)| &text[at..at + one.len_utf8()])
}
