//! Stepped slices of characters from a text.

/// The characters at `from:to:step`, or a stop when `step` is 0.
pub fn text_slice_step(
    text: &str,
    from: Option<i64>,
    to: Option<i64>,
    step: i64,
    line: u32,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    slice_indices(chars.len(), from, to, step, line).into_iter().map(|at| chars[at]).collect()
}
