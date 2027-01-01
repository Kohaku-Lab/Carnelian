//! Checked integer operations on arbitrary-size integers.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Pow, Signed, Zero};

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

/// An integer power reduced to a remainder with the modulus's sign.
pub fn power_mod(
    base: &BigInt,
    exponent: &BigInt,
    modulus: &BigInt,
) -> Result<BigInt, &'static str> {
    if modulus.is_zero() {
        return Err("the modulus of `pow` cannot be zero");
    }
    if modulus.abs() == BigInt::from(1) {
        return Ok(BigInt::zero());
    }
    if exponent.is_negative() {
        let inverse = base.modinv(modulus).ok_or("the base has no inverse for this modulus")?;
        return Ok(inverse.modpow(&-exponent, modulus));
    }
    Ok(base.modpow(exponent, modulus))
}

/// The nearest multiple of the decimal unit, with an even quotient on ties.
pub fn round(value: &BigInt, digits: i64) -> BigInt {
    if digits >= 0 {
        return value.clone();
    }
    let places = digits.unsigned_abs();
    if places > value.bits() / 3 + 1 {
        return BigInt::zero();
    }

    let unit = Pow::pow(BigInt::from(10), places);
    let (mut n, rem) = value.div_rem(&unit);
    let twice = rem.abs() << 1_usize;
    if twice > unit || twice == unit && n.is_odd() {
        n += value.signum();
    }
    n * unit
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
