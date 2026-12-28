//! One float by another, rounded down.

/// `a / b` rounded down, or a stop that names the line when `b` is 0.
pub fn floor_divide(a: f64, b: f64, line: u32) -> f64 {
    if b == 0.0 {
        panic!("{FILE}:{line}: division by zero");
    }

    // The remainder first, so that what is divided gives a whole number.
    let rest = a % b;
    let mut whole = (a - rest) / b;
    if rest != 0.0 && (rest < 0.0) != (b < 0.0) {
        whole -= 1.0;
    }
    if whole == 0.0 {
        return 0.0_f64.copysign(a / b);
    }

    let down = whole.floor();
    if whole - down > 0.5 { down + 1.0 } else { down }
}
