//! Splitting a text around the first or last occurrence of a separator.

/// Splits `text` into `(before, sep, after)` around the first or last `sep`.
pub fn partition(text: &str, sep: &str, from_right: bool, line: u32) -> (String, String, String) {
    if sep.is_empty() {
        panic!("{FILE}:{line}: empty separator");
    }

    let found = if from_right { text.rsplit_once(sep) } else { text.split_once(sep) };
    match found {
        Some((before, after)) => (before.to_owned(), sep.to_owned(), after.to_owned()),
        None if from_right => (String::new(), String::new(), text.to_owned()),
        None => (text.to_owned(), String::new(), String::new()),
    }
}
