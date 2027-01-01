//! A signed integer with a single representation for each value.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use num_bigint::BigInt as Num;
use num_traits::{Signed, ToPrimitive};

/// An arbitrary-size integer. Values in the signed 64-bit range live in the value itself.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BigInt(Value);

/// The large form only holds numbers outside the signed 64-bit range.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Value {
    Small(i64),
    Large(Box<Num>),
}

impl BigInt {
    /// The signed word when it holds the whole value.
    #[inline]
    pub(super) fn small(&self) -> Option<i64> {
        match self.0 {
            Value::Small(n) => Some(n),
            Value::Large(_) => None,
        }
    }

    /// A number for an API taking `&num_bigint::BigInt`. Large values are borrowed.
    pub fn to_num(&self) -> Cow<'_, Num> {
        match &self.0 {
            Value::Small(n) => Cow::Owned(Num::from(*n)),
            Value::Large(n) => Cow::Borrowed(n),
        }
    }

    /// The number of bits in the magnitude, not counting a sign bit.
    #[inline]
    pub fn bits(&self) -> u64 {
        match &self.0 {
            Value::Small(n) => u64::from(64 - n.unsigned_abs().leading_zeros()),
            Value::Large(n) => n.bits(),
        }
    }

    /// A signed string in base 2 through 36.
    pub fn to_str_radix(&self, radix: u32) -> String {
        self.to_num().to_str_radix(radix)
    }

    /// The signed two's complement integer in little-endian bytes.
    pub fn from_signed_bytes_le(bytes: &[u8]) -> Self {
        if bytes.len() > 8 {
            return Num::from_signed_bytes_le(bytes).into();
        }
        let negative = bytes.last().is_some_and(|&b| b >= 128);
        let mut word = [if negative { 255 } else { 0 }; 8];
        word[..bytes.len()].copy_from_slice(bytes);
        Self::from(i64::from_le_bytes(word))
    }

    /// The shortest signed little-endian byte sequence, with a byte for zero.
    pub fn to_signed_bytes_le(&self) -> Vec<u8> {
        match &self.0 {
            Value::Small(n) => {
                let bits = if *n < 0 { !n } else { *n };
                let length = (64 - bits.leading_zeros()) / 8 + 1;
                n.to_le_bytes()[..length as usize].to_vec()
            }
            Value::Large(n) => n.to_signed_bytes_le(),
        }
    }
}

impl From<i128> for BigInt {
    fn from(n: i128) -> Self {
        match i64::try_from(n) {
            Ok(word) => Self::from(word),
            Err(_) => Self::from(Num::from(n)),
        }
    }
}

impl From<i64> for BigInt {
    #[inline]
    fn from(n: i64) -> Self {
        Self(Value::Small(n))
    }
}

impl From<i32> for BigInt {
    fn from(n: i32) -> Self {
        Self::from(i64::from(n))
    }
}

impl From<bool> for BigInt {
    fn from(n: bool) -> Self {
        Self::from(i64::from(n))
    }
}

impl From<Num> for BigInt {
    fn from(n: Num) -> Self {
        match n.to_i64() {
            Some(word) => Self::from(word),
            None => Self(Value::Large(Box::new(n))),
        }
    }
}

impl From<BigInt> for Num {
    fn from(n: BigInt) -> Self {
        match n.0 {
            Value::Small(word) => Num::from(word),
            Value::Large(number) => *number,
        }
    }
}

impl TryFrom<BigInt> for i64 {
    type Error = BigInt;

    fn try_from(n: BigInt) -> Result<Self, Self::Error> {
        n.small().ok_or(n)
    }
}

impl TryFrom<BigInt> for usize {
    type Error = BigInt;

    fn try_from(n: BigInt) -> Result<Self, Self::Error> {
        use num_traits::ToPrimitive;
        match n.small() {
            Some(word) => usize::try_from(word).map_err(|_| n),
            None => n.to_num().to_usize().ok_or(n),
        }
    }
}

impl FromStr for BigInt {
    type Err = num_bigint::ParseBigIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if let Ok(n) = text.parse::<i64>() {
            return Ok(n.into());
        }
        text.parse::<Num>().map(Self::from)
    }
}

impl Ord for BigInt {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.0, &other.0) {
            (Value::Small(a), Value::Small(b)) => a.cmp(b),
            (Value::Large(a), Value::Large(b)) => a.cmp(b),
            (Value::Large(n), _) if n.is_negative() => Ordering::Less,
            (_, Value::Large(n)) if n.is_positive() => Ordering::Less,
            _ => Ordering::Greater,
        }
    }
}

impl PartialOrd for BigInt {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Value::Small(n) => n.fmt(f),
            Value::Large(n) => n.fmt(f),
        }
    }
}

impl fmt::Debug for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
