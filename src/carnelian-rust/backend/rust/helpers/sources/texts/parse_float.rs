//! Floats in texts.

/// The float in a text, which may have space around it, a sign, and `_` between digits.
pub fn parse_float(text: &str) -> Result<f64, ParseError> {
    let word = strip(text);

    let letters: Vec<char> = word.chars().collect();
    let is_digit = |at: usize| letters.get(at).is_some_and(char::is_ascii_digit);
    let is_right = |at: usize| at > 0 && is_digit(at - 1) && is_digit(at + 1);
    let marks_are_right = (0..letters.len()).all(|at| letters[at] != '_' || is_right(at));

    match word.replace('_', "").parse() {
        Ok(number) if marks_are_right => Ok(number),
        _ => Err(ParseError { message: format!("{text:?} is no float") }),
    }
}
