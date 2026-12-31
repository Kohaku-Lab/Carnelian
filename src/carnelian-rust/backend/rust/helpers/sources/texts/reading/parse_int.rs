//! Ints in texts.

/// The int in a text, which may have space around it, a sign, and `_` between digits.
pub fn parse_int(text: &str) -> Result<i64, ParseError> {
    let word = strip(text);
    let digits = word.strip_prefix(['+', '-']).unwrap_or(word);

    let is_int = digits.split('_').all(|part| {
        !part.is_empty() && part.bytes().all(|one| one.is_ascii_digit())
    });
    if !is_int {
        return Err(ParseError { __prior: Vec::new(), message: format!("{text:?} is no int") });
    }

    let number = match word.contains('_') {
        true => word.replace('_', "").parse(),
        false => word.parse(),
    };
    number.map_err(|_| ParseError { __prior: Vec::new(), message: format!("{text:?} does not fit into int") })
}
