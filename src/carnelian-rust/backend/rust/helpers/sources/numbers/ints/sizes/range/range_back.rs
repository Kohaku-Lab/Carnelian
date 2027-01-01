//! A stepped range from its last reachable item back to its first.

/// Widen before taking a difference or reversing the most negative step.
pub fn range_back(from: i64, to: i64, step: i64, line: u32) -> impl Iterator<Item = i64> {
    if step == 0 {
        panic!("{FILE}:{line}: with steps of 0 this never ends");
    }
    let (a, b, s) = (i128::from(from), i128::from(to), i128::from(step));
    let distance = if s > 0 { b - a } else { a - b };
    let count = (distance.max(0) + s.abs() - 1) / s.abs();
    (0..count).rev().map(move |i| (a + s * i) as i64)
}
