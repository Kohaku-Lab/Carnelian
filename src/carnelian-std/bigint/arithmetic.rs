//! Checked integer operations on arbitrary-size integers.

use num_bigint::BigInt as Num;
use num_integer::Integer;
use num_traits::{Pow, Signed, Zero};

use super::BigInt;

/// A quotient rounded towards negative infinity and the corresponding remainder.
#[inline]
pub fn divmod(a: &BigInt, b: &BigInt) -> Result<(BigInt, BigInt), &'static str> {
    if let (Some(x), Some(y)) = (a.small(), b.small()) {
        if y == 0 {
            return Err("division by zero");
        }

        if let Some(q) = x.checked_div(y) {
            let r = x % y;
            return Ok(if opposite(r, y) {
                ((q - 1).into(), (r + y).into())
            } else {
                (q.into(), r.into())
            });
        }
    }

    large_divmod(a, b)
}

/// Full-precision division, including the quotient of the smallest word by −1.
#[cold]
fn large_divmod(a: &BigInt, b: &BigInt) -> Result<(BigInt, BigInt), &'static str> {
    if b.small() == Some(0) {
        return Err("division by zero");
    }
    let (q, r) = a.to_num().div_mod_floor(&b.to_num());
    Ok((q.into(), r.into()))
}

/// A nonzero remainder with the wrong sign for the divisor.
#[inline]
fn opposite(r: i64, divisor: i64) -> bool {
    r != 0 && (r ^ divisor) < 0
}

/// The quotient rounded towards negative infinity.
#[inline]
pub fn floor(a: &BigInt, b: &BigInt) -> Result<BigInt, &'static str> {
    divmod(a, b).map(|(q, _)| q)
}

/// The remainder with the sign of the divisor.
#[inline]
pub fn remainder(a: &BigInt, b: &BigInt) -> Result<BigInt, &'static str> {
    if let (Some(x), Some(y)) = (a.small(), b.small()) {
        if y == 0 {
            return Err("division by zero");
        }
        let r = x.wrapping_rem(y);
        return Ok(BigInt::from(if opposite(r, y) { r + y } else { r }));
    }
    large_divmod(a, b).map(|(_, r)| r)
}

/// An integer raised to a nonnegative power.
pub fn power(base: &BigInt, exponent: i64) -> Result<BigInt, &'static str> {
    let exponent = u64::try_from(exponent).map_err(|_| "a negative power gives no integer")?;
    if let Some(n) = base.small() {
        if let Ok(k) = u32::try_from(exponent) {
            if let Some(value) = n.checked_pow(k) {
                return Ok(value.into());
            }
        }
    }
    Ok(Pow::pow(base.to_num().as_ref(), exponent).into())
}

/// An integer power reduced to a remainder with the modulus's sign.
pub fn power_mod(
    base: &BigInt,
    exponent: &BigInt,
    modulus: &BigInt,
) -> Result<BigInt, &'static str> {
    let (base, exponent, modulus) = (base.to_num(), exponent.to_num(), modulus.to_num());
    if modulus.is_zero() {
        return Err("the modulus of `pow` cannot be zero");
    }
    if modulus.abs() == Num::from(1) {
        return Ok(BigInt::from(0));
    }

    if exponent.is_negative() {
        let inverse = base.modinv(&modulus).ok_or("the base has no inverse for this modulus")?;
        return Ok(inverse.modpow(&-exponent.as_ref(), &modulus).into());
    }
    Ok(base.modpow(&exponent, &modulus).into())
}

/// The nearest multiple of the decimal unit, with an even quotient on ties.
pub fn round(value: &BigInt, digits: i64) -> BigInt {
    if digits >= 0 {
        return value.clone();
    }
    let places = digits.unsigned_abs();
    if places > value.bits() / 3 + 1 {
        return BigInt::from(0);
    }

    if let Some(n) = value.small() {
        let unit = 10_i128.pow(places as u32);
        let (mut q, r) = (i128::from(n) / unit, i128::from(n) % unit);
        let twice = r.abs() * 2;
        if twice > unit || twice == unit && q % 2 != 0 {
            q += i128::from(n.signum());
        }
        if let Ok(result) = i64::try_from(q * unit) {
            return result.into();
        }
    }

    let value = value.to_num();
    let unit = Pow::pow(Num::from(10), places);
    let (mut n, rem) = value.div_rem(&unit);
    let twice = rem.abs() << 1_usize;
    if twice > unit || twice == unit && n.is_odd() {
        n += value.signum();
    }
    (n * unit).into()
}

/// An integer shifted to the left.
pub fn left(value: &BigInt, count: i64) -> Result<BigInt, &'static str> {
    let count = u64::try_from(count).map_err(|_| "a shift cannot be negative")?;
    if let Some(n) = value.small() {
        if n == 0 || count < 64 && ((n << count) >> count) == n {
            return Ok(n.wrapping_shl(count as u32).into());
        }
    }
    Ok((value.to_num().as_ref() << count).into())
}

/// An integer shifted to the right with its sign preserved.
pub fn right(value: &BigInt, count: i64) -> Result<BigInt, &'static str> {
    let count = u64::try_from(count).map_err(|_| "a shift cannot be negative")?;
    if let Some(n) = value.small() {
        return Ok((n >> count.min(63)).into());
    }
    Ok((value.to_num().as_ref() >> count).into())
}
