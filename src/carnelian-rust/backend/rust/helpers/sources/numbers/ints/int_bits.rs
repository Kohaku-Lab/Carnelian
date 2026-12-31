//! The bits of ints.

/// `a << b`, if it fits.
fn left(a: i64, b: i64) -> Result<i64, &'static str> {
    if b < 0 {
        return Err("a negative number of steps");
    }
    i64::try_from(i128::from(a) << b.min(64)).map_err(|_| TOO_LARGE)
}

/// `a >> b`.
fn right(a: i64, b: i64) -> Result<i64, &'static str> {
    match b {
        ..=-1 => Err("a negative number of steps"),
        _ => Ok(a >> b.min(63)),
    }
}

steps! {
    BitOr bitor |a: i64, b| Ok(a | b);
    BitAnd bitand |a: i64, b| Ok(a & b);
    BitXor bitxor |a: i64, b| Ok(a ^ b);
    Shl shl left;
    Shr shr right;
}
