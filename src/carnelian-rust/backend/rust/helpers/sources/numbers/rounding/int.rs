//! Decimal rounding without converting an integer to a float.

/// The closest multiple of a power of ten, preferring an even quotient on a tie.
pub fn round_int(value: i64, digits: i64, line: u32) -> i64 {
    if digits >= 0 {
        return value;
    }
    if digits < -19 {
        return 0;
    }

    let value = i128::from(value);
    let unit = 10_i128.pow((-digits) as u32);
    let mut n = value / unit;
    let twice = (value % unit).abs() * 2;
    if twice > unit || twice == unit && n % 2 != 0 {
        n += value.signum();
    }
    i64::try_from(n * unit).unwrap_or_else(|_| {
        panic!("{FILE}:{line}: the rounded value does not fit into int")
    })
}
