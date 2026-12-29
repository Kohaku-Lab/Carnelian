//! Checked integer operations on arbitrary-size integers.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Pow, Zero};

/// A quotient rounded towards negative infinity and the corresponding remainder.
pub fn divmod(a: &BigInt, b: &BigInt) -> Result<(BigInt, BigInt), &'static str> {
    if b.is_zero() {
        return Err("division by zero");
    }
    Ok(a.div_mod_floor(b))
}

/// The quotient rounded towards negative infinity.
pub fn floor(a: &BigInt, b: &BigInt) -> Result<BigInt, &'static str> {
    divmod(a, b).map(|(q, _)| q)
}

/// The remainder with the sign of the divisor.
pub fn remainder(a: &BigInt, b: &BigInt) -> Result<BigInt, &'static str> {
    divmod(a, b).map(|(_, r)| r)
}

/// An integer raised to a nonnegative power.
pub fn power(base: &BigInt, exponent: i64) -> Result<BigInt, &'static str> {
    let exponent = u64::try_from(exponent).map_err(|_| "a negative power gives no integer")?;
    Ok(Pow::pow(base, exponent))
}

/// An integer shifted to the left.
pub fn left(value: &BigInt, count: i64) -> Result<BigInt, &'static str> {
    let count = u64::try_from(count).map_err(|_| "a shift cannot be negative")?;
    Ok(value << count)
}

/// An integer shifted to the right with its sign preserved.
pub fn right(value: &BigInt, count: i64) -> Result<BigInt, &'static str> {
    let count = u64::try_from(count).map_err(|_| "a shift cannot be negative")?;
    Ok(value >> count)
}
