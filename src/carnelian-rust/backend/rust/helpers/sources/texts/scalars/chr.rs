//! A Unicode code point as text.

/// Gives the character or stops at a number that is not a Unicode scalar.
pub fn chr(number: i64, line: u32) -> String {
    let value = u32::try_from(number).ok().and_then(char::from_u32);
    match value {
        Some(ch) => ch.to_string(),
        None => panic!("{FILE}:{line}: {number} is not a Unicode scalar"),
    }
}
