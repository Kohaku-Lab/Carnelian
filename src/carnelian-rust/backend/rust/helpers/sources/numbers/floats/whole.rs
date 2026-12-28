//! Floats as ints.

/// A float without what is behind its point, or a stop that names the line.
pub fn whole(number: f64, line: u32) -> i64 {
    let ends = -9223372036854775808.0..9223372036854775808.0;
    if !ends.contains(&number) {
        panic!("{FILE}:{line}: {number} does not fit into int");
    }
    number as i64
}
