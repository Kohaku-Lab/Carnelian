//! Floats in texts.

/// The float in a text, which may have space around it, a sign, and `_` between digits.
pub fn parse_float(text: &str) -> Result<f64, ParseError> {
    let word = strip(text);
    let number = match word.contains('_') {
        true => word.replace('_', "").parse().ok().filter(|_| are_between_digits(word)),
        false => word.parse().ok(),
    };
    number.ok_or_else(|| ParseError { __prior: Vec::new(), message: format!("{text:?} is no float") })
}

/// Whether every `_` stands between two digits.
fn are_between_digits(word: &str) -> bool {
    let letters = word.as_bytes();
    let is_digit = |at: usize| letters.get(at).is_some_and(u8::is_ascii_digit);
    let is_right = |at: usize| at > 0 && is_digit(at - 1) && is_digit(at + 1);
    (0..letters.len()).all(|at| letters[at] != b'_' || is_right(at))
}
