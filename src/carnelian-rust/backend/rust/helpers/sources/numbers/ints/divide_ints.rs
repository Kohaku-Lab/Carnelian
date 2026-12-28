//! One int by another.

/// The float that is nearest to `a / b`, or a stop that names the line when `b` is 0.
pub fn divide_ints(a: i64, b: i64, line: u32) -> f64 {
    if b == 0 {
        panic!("{FILE}:{line}: division by zero");
    }

    // Up to here every int is a float.
    let end = 1 << 53;
    if a.unsigned_abs() <= end && b.unsigned_abs() <= end {
        return a as f64 / b as f64;
    }

    // As many digits as there are, with a last one that says whether more would follow.
    let (above, below) = (a.unsigned_abs() as u128, b.unsigned_abs() as u128);
    let shift = above.leading_zeros().min(127);
    let above = above << shift;
    let digits = above / below | u128::from(above % below != 0);

    let size = digits as f64 * f64::from_bits(u64::from(1023 - shift) << 52);
    if (a < 0) == (b < 0) { size } else { -size }
}
