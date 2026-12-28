//! Floats that are rounded.

/// The nearest int, the even one of two, or a stop that names the line when it does not fit.
pub fn round(number: f64, line: u32) -> i64 {
    let ends = -9223372036854775808.0..9223372036854775808.0;
    if !ends.contains(&number) {
        panic!("{FILE}:{line}: {number} does not fit into int");
    }
    number.round_ties_even() as i64
}
