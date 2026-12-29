//! The words of a text, as texts of their own.

/// The parts of a text between its space.
pub fn split_space(text: &str) -> Vec<String> {
    words(text).into_iter().map(String::from).collect()
}
