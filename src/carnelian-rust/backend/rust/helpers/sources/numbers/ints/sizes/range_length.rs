//! Counts a range without taking any of its steps.

/// The difference between any two signed words and either magnitude fit into i128.
pub fn range_length<T: Into<i128>>(from: T, to: T, step: T, line: u32) -> i64 {
    let (from, to, step) = (from.into(), to.into(), step.into());
    if step == 0 {
        panic!("{FILE}:{line}: the step of a range cannot be zero");
    }
    let distance = if step > 0 { to - from } else { from - to };
    let count = if distance > 0 { 1 + (distance - 1) / step.abs() } else { 0 };
    i64::try_from(count).unwrap_or_else(|_| panic!("{FILE}:{line}: range length does not fit into int"))
}
