//! The order of floats.

/// The order of two floats, or a stop that names the line when one is NaN.
pub fn order(a: f64, b: f64, line: u32) -> std::cmp::Ordering {
    match a.partial_cmp(&b) {
        Some(order) => order,
        None => panic!("{FILE}:{line}: NaN has no order"),
    }
}
