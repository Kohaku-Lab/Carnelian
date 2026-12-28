//! Ints without their sign.

/// An int without its sign, or a stop that names the line when that does not fit.
pub fn abs(number: i64, line: u32) -> i64 {
    match number.checked_abs() {
        Some(number) => number,
        None => panic!("{FILE}:{line}: the result does not fit into int"),
    }
}
