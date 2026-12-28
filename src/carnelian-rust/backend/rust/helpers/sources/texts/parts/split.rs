//! Texts that are cut into parts.

/// The parts between every `between`, or a stop that names the line when that is empty.
pub fn split(text: &str, between: &str, line: u32) -> Vec<String> {
    if between.is_empty() {
        panic!("{FILE}:{line}: there is nothing to split at");
    }
    text.split(between).map(String::from).collect()
}
