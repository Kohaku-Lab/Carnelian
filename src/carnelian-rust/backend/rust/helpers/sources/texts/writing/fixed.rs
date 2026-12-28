//! Floats with some digits behind the point.

/// A float with this many digits behind the point.
pub fn fixed(number: f64, digits: usize) -> String {
    if number.is_nan() { "nan".to_owned() } else { format!("{number:.digits$}") }
}
