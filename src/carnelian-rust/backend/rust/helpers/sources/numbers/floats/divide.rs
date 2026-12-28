//! One float by another.

/// `a / b`, or a stop that names the line when `b` is 0.
pub fn divide(a: f64, b: f64, line: u32) -> f64 {
    if b == 0.0 {
        panic!("{FILE}:{line}: division by zero");
    }
    a / b
}
