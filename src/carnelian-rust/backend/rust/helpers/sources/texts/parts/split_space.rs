//! The words of a text.

/// The parts of a text between its space.
pub fn split_space(text: &str) -> Vec<String> {
    let is_space = |one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one);
    text.split(is_space).filter(|part| !part.is_empty()).map(String::from).collect()
}
