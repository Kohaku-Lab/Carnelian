//! Sizes computed for formatted fields.

/// A width or precision within the same limits as a literal one.
pub fn format_size(value: i64, width: bool, line: u32) -> i64 {
    let (what, end) = if width { ("width", 999) } else { ("precision", 99) };
    if !(0..=end).contains(&value) {
        panic!("{FILE}:{line}: the {what} must be 0 to {end}, not {value}");
    }
    value
}
