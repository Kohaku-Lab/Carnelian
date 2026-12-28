//! What is left when one float is divided by another.

/// What is left, with the sign of `b`, or a stop that names the line when `b` is 0.
pub fn remainder(a: f64, b: f64, line: u32) -> f64 {
    if b == 0.0 {
        panic!("{FILE}:{line}: division by zero");
    }

    let rest = a % b;
    if rest == 0.0 {
        0.0_f64.copysign(b)
    } else if (rest < 0.0) != (b < 0.0) {
        rest + b
    } else {
        rest
    }
}
