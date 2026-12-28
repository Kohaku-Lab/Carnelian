//! Floats to a power.

/// `a` to the power of `b`, or a stop that names the line when that is no float.
pub fn power(a: f64, b: f64, line: u32) -> f64 {
    let result = a.powf(b);

    if a == 0.0 && b < 0.0 {
        panic!("{FILE}:{line}: division by zero");
    }
    if result.is_nan() && !a.is_nan() && !b.is_nan() {
        panic!("{FILE}:{line}: a number below 0 has no such power");
    }
    if result.is_infinite() && a.is_finite() && b.is_finite() {
        panic!("{FILE}:{line}: the result does not fit into float");
    }
    result
}
