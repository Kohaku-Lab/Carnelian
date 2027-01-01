//! Text and number conversions for arbitrary-size integers.

use num_bigint::BigInt as Num;
use num_traits::{FromPrimitive, ToPrimitive};

use super::BigInt;

/// A checked integer literal in the given base.
pub fn literal(digits: &str, radix: u32) -> BigInt {
    if let Ok(n) = i64::from_str_radix(digits, radix) {
        return n.into();
    }
    Num::parse_bytes(digits.as_bytes(), radix).expect("checked bigint literal").into()
}

/// A decimal integer with optional sign and underscores between digits.
pub fn parse(text: &str) -> Option<BigInt> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.split('_').any(str::is_empty) {
        return None;
    }
    text.parse().ok()
}

/// An integer with optional prefix and separators, including Python's base-zero rule.
pub fn radix(word: &str, base: i64) -> Option<BigInt> {
    if base != 0 && !(2..=36).contains(&base) {
        return None;
    }
    let unsigned = word.strip_prefix(['+', '-']).unwrap_or(word);
    let prefix = match unsigned.as_bytes() {
        [b'0', b'b' | b'B', ..] => Some(2),
        [b'0', b'o' | b'O', ..] => Some(8),
        [b'0', b'x' | b'X', ..] => Some(16),
        _ => None,
    };

    let radix = if base == 0 { prefix.unwrap_or(10) } else { base as u32 };
    let digits = if prefix == Some(radix) {
        let rest = &unsigned[2..];
        rest.strip_prefix('_').unwrap_or(rest)
    } else {
        unsigned
    };
    let zeros = base == 0 && prefix.is_none() && digits.starts_with('0');
    if digits.split('_').any(str::is_empty) || zeros && digits.contains(|c| c != '0' && c != '_') {
        return None;
    }

    let n = Num::parse_bytes(digits.as_bytes(), radix)?;
    Some(if word.starts_with('-') { -n } else { n }.into())
}

/// Clamps a slice bound or shift count that is beyond every addressable position.
pub fn bound(value: &BigInt) -> i64 {
    value.small().unwrap_or_else(|| if value < &BigInt::from(0) { i64::MIN } else { i64::MAX })
}

/// The hash of a Python integer on a 64-bit machine.
pub fn hash(value: &BigInt) -> i64 {
    let modulus = (1_i64 << 61) - 1;
    let rem = match value.small() {
        Some(n) => n % modulus,
        None => (value.to_num().as_ref() % modulus).to_i64().expect("61-bit remainder"),
    };
    match rem {
        -1 => -2,
        n => n,
    }
}

/// The magnitude of the integer.
pub fn absolute(value: &BigInt) -> BigInt {
    if value < &BigInt::from(0) {
        -value
    } else {
        value.clone()
    }
}

/// A machine integer when the value fits.
pub fn integer(value: &BigInt) -> Result<i64, &'static str> {
    value.small().ok_or("this bigint does not fit into int")
}

/// The finite float nearest the given integer.
pub fn float(value: &BigInt) -> Result<f64, &'static str> {
    if let Some(n) = value.small() {
        return Ok(n as f64);
    }
    value.to_num().to_f64().filter(|n| n.is_finite()).ok_or("this bigint does not fit into float")
}

/// A finite float truncated towards zero.
pub fn number(value: f64) -> Result<BigInt, &'static str> {
    if let Some(n) = value.to_i64() {
        return Ok(n.into());
    }
    Num::from_f64(value).map(BigInt::from).ok_or("infinity and NaN are not integers")
}

/// Compares a float on the left with an integer on the right.
pub fn compare_float(value: f64, other: &BigInt) -> f64 {
    -compare(other, value)
}

/// A float that compares with zero as the integer compares with the float.
pub fn compare(value: &BigInt, other: f64) -> f64 {
    let Ok(whole) = number(other) else {
        return -other;
    };

    match value.cmp(&whole) {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Equal => -other.fract(),
    }
}
