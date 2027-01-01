//! A single-precision destination for a floating-point value.

/// A finite number must stay finite when stored in thirty-two bits.
pub fn fit_float(number: f64, line: u32) -> f32 {
    let stored = number as f32;
    if number.is_finite() && !stored.is_finite() {
        panic!("{FILE}:{line}: {number} does not fit into f32");
    }
    stored
}
