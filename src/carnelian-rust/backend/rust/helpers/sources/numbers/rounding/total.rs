//! The result of a compensated sum.

/// Keeps the sign of a zero and does not correct a non-finite result.
pub fn total_float((sum, lost): (f64, f64)) -> f64 {
    if lost != 0.0 && lost.is_finite() { sum + lost } else { sum }
}
