//! The bits of ints.

/// `a << b`, if it fits.
fn left(a: i64, b: i64) -> Result<i64, &'static str> {
    if b < 0 {
        return Err("a negative number of steps");
    }
    let factor = u32::try_from(b).ok().and_then(|b| 1i64.checked_shl(b)).filter(|one| *one > 0);
    match (a, factor) {
        (0, _) => Ok(0),
        (_, Some(factor)) => a.checked_mul(factor).ok_or(TOO_LARGE),
        (_, None) => Err(TOO_LARGE),
    }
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
