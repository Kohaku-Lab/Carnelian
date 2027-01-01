//! Integer operators for owned and borrowed operands.

use std::iter::Sum;
use std::ops::{
    Add, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Mul, MulAssign,
    Neg, Shl, Sub, SubAssign,
};

use num_bigint::BigInt as Num;

use super::BigInt;

/// The full-precision result when either an input or the output needs more than a word.
#[cold]
fn promoted(a: &BigInt, b: &BigInt, op: fn(&Num, &Num) -> Num) -> BigInt {
    op(&a.to_num(), &b.to_num()).into()
}

/// The same operator on two signed words or their full-precision values.
macro_rules! binary {
    ($trait:ident, $method:ident, $assign:ident, $update:ident, $op:tt, $small:expr) => {
        impl $trait for &BigInt {
            type Output = BigInt;

            #[inline]
            fn $method(self, other: Self) -> BigInt {
                if let (Some(a), Some(b)) = (self.small(), other.small()) {
                    if let Some(result) = ($small)(a, b) {
                        return BigInt::from(result);
                    }
                }
                promoted(self, other, |a, b| a $op b)
            }
        }

        impl $trait<&BigInt> for BigInt {
            type Output = BigInt;

            #[inline]
            fn $method(self, other: &BigInt) -> BigInt {
                &self $op other
            }
        }

        impl $trait<BigInt> for &BigInt {
            type Output = BigInt;

            #[inline]
            fn $method(self, other: BigInt) -> BigInt {
                self $op &other
            }
        }

        impl $trait for BigInt {
            type Output = BigInt;

            #[inline]
            fn $method(self, other: Self) -> BigInt {
                &self $op &other
            }
        }

        impl $assign<&BigInt> for BigInt {
            #[inline]
            fn $update(&mut self, other: &BigInt) {
                *self = &*self $op other;
            }
        }

        impl $assign for BigInt {
            #[inline]
            fn $update(&mut self, other: Self) {
                self.$update(&other);
            }
        }

        impl $trait<i32> for &BigInt {
            type Output = BigInt;

            fn $method(self, other: i32) -> BigInt {
                self $op &BigInt::from(other)
            }
        }
    };
}

binary!(Add, add, AddAssign, add_assign, +, i64::checked_add);
binary!(Sub, sub, SubAssign, sub_assign, -, i64::checked_sub);
binary!(Mul, mul, MulAssign, mul_assign, *, i64::checked_mul);
binary!(BitAnd, bitand, BitAndAssign, bitand_assign, &, |a: i64, b| Some(a & b));
binary!(BitOr, bitor, BitOrAssign, bitor_assign, |, |a: i64, b| Some(a | b));
binary!(BitXor, bitxor, BitXorAssign, bitxor_assign, ^, |a: i64, b| Some(a ^ b));

impl Neg for &BigInt {
    type Output = BigInt;

    #[inline]
    fn neg(self) -> BigInt {
        if let Some(n) = self.small().and_then(i64::checked_neg) {
            return BigInt::from(n);
        }
        BigInt::from(-self.to_num().as_ref())
    }
}

impl Neg for BigInt {
    type Output = Self;

    fn neg(self) -> Self {
        -&self
    }
}

impl Shl<i32> for &BigInt {
    type Output = BigInt;

    fn shl(self, count: i32) -> BigInt {
        super::left(self, i64::from(count)).expect("a nonnegative shift count")
    }
}

impl<'a> Sum<&'a BigInt> for BigInt {
    fn sum<I: Iterator<Item = &'a BigInt>>(iter: I) -> Self {
        iter.fold(Self::from(0), |sum, item| sum + item)
    }
}

impl Sum for BigInt {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::from(0), |sum, item| sum + item)
    }
}
