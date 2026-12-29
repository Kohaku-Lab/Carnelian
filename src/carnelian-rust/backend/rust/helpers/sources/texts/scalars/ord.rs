//! The number of a character.

/// Gives the code point of a single Unicode character.
pub fn ord(text: &str, line: u32) -> i64 {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => i64::from(u32::from(ch)),
        _ => panic!("{FILE}:{line}: ord needs exactly one character"),
    }
}
