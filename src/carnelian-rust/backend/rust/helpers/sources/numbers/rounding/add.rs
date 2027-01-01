//! One term of a compensated sum of floats.

/// The running total and the rounding error left for the final addition.
pub fn add_float((sum, lost): (f64, f64), x: f64) -> (f64, f64) {
    let next = sum + x;
    let error = if sum.abs() >= x.abs() { (sum - next) + x } else { (x - next) + sum };
    (next, lost + error)
}
