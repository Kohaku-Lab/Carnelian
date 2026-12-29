//! Pieces of a text.

/// What stands between every `between`, or a stop that names the line when that is empty.
pub fn cut<'a>(text: &'a str, between: &str, line: u32) -> Vec<&'a str> {
    if between.is_empty() {
        panic!("{FILE}:{line}: there is nothing to split at");
    }
    text.split(between).collect()
}
