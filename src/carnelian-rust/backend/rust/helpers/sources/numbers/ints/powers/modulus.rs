//! Integer powers with a modulus.

/// A power reduced at every multiplication, with the same sign as the modulus.
pub fn power_mod(base: i64, exponent: i64, modulus: i64, line: u32) -> i64 {
    if modulus == 0 {
        panic!("{FILE}:{line}: the modulus of `pow` cannot be zero");
    }
    let m = i128::from(modulus).abs();
    let mut factor = i128::from(base).rem_euclid(m);
    if exponent < 0 {
        factor = inverse(factor, m, line);
    }

    let mut count = exponent.unsigned_abs();
    let mut value = 1 % m;
    while count != 0 {
        if count & 1 != 0 {
            value = value * factor % m;
        }
        count >>= 1;
        factor = factor * factor % m;
    }

    if modulus < 0 && value != 0 {
        value -= m;
    }
    value as i64
}

/// The multiplicative inverse for a negative exponent.
fn inverse(mut x: i128, m: i128, line: u32) -> i128 {
    let (mut y, mut a, mut b) = (m, 1, 0);
    while y != 0 {
        let q = x / y;
        (x, y) = (y, x % y);
        (a, b) = (b, a - q * b);
    }
    if x != 1 {
        panic!("{FILE}:{line}: the base has no inverse for this modulus");
    }
    a.rem_euclid(m)
}
