//! An integer ratio rounded once to the nearest representable float.

use num_bigint::BigUint;
use num_integer::Integer;
use num_traits::{ToPrimitive, Zero};

use super::BigInt;

/// The ratio, including signed zero for results below the range of a float.
pub fn divide(a: &BigInt, b: &BigInt) -> Result<f64, &'static str> {
    if b.small() == Some(0) {
        return Err("division by zero");
    }
    if let (Some(x), Some(y)) = (a.small(), b.small()) {
        if a.bits() <= 53 && b.bits() <= 53 {
            return Ok(x as f64 / y as f64);
        }
    }

    let (a, b) = (a.to_num(), b.to_num());
    let quotient = magnitude(a.magnitude(), b.magnitude());
    if !quotient.is_finite() {
        return Err("the result does not fit into float");
    }
    Ok(if (a.sign() == num_bigint::Sign::Minus) != (b.sign() == num_bigint::Sign::Minus) {
        -quotient
    } else {
        quotient
    })
}

/// The positive ratio rounded to 53 significant bits, or fewer for a subnormal.
fn magnitude(a: &BigUint, b: &BigUint) -> f64 {
    let mut exponent = a.bits() as i64 - b.bits() as i64;
    if a.is_zero() || exponent < -1075 {
        return 0.0;
    }
    if exponent > 1024 {
        return f64::INFINITY;
    }

    let smaller = if exponent >= 0 { a < &(b << exponent) } else { &(a << -exponent) < b };
    exponent -= i64::from(smaller);
    let unit = (exponent - 52).max(-1074);
    let mut mantissa = if unit >= 0 { rounded(a, &(b << unit)) } else { rounded(&(a << -unit), b) };
    if mantissa == 1 << 53 {
        mantissa >>= 1;
        exponent += 1;
    }

    if exponent > 1023 {
        f64::INFINITY
    } else {
        let scale = (exponent + 1022).max(0) as u64;
        f64::from_bits((scale << 52) + mantissa)
    }
}

/// The nearest integer to a ratio, with ties going to even.
fn rounded(a: &BigUint, b: &BigUint) -> u64 {
    let (quotient, remainder) = a.div_rem(b);
    let twice = remainder << 1_u8;
    let up = &twice > b || (&twice == b && quotient.is_odd());
    quotient.to_u64().expect("53-bit mantissa") + u64::from(up)
}
