//! Ints beside floats.

/// Where an int stands to a float: below zero, zero, above zero, or NaN.
pub fn exact(int: i64, float: f64) -> f64 {
    if float.is_nan() {
        return f64::NAN;
    }

    // Outside of these ends there is no int, and inside of them the cast is exact.
    let ends = -9223372036854775808.0..9223372036854775808.0;
    if !ends.contains(&float) {
        return if float > 0.0 { -1.0 } else { 1.0 };
    }

    let whole = float.trunc();
    match int.cmp(&(whole as i64)) {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => whole - float,
        std::cmp::Ordering::Greater => 1.0,
    }
}
