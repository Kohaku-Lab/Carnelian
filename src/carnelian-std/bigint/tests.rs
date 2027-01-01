//! Rounding, signs, and range checks for arbitrary-size integers.

use std::borrow::Cow;
use std::collections::HashMap;

use num_bigint::BigInt as Num;
use num_integer::Integer;
use num_traits::{FromPrimitive, Signed, ToPrimitive};

use super::{
    absolute, compare, divide, divmod, float, hash, integer, left, number, parse, power, remainder,
    right, round, BigInt,
};

/// Large numerator and denominator, ties at the edge of a float and near zero.
#[test]
fn rounded_ratios() {
    let two = BigInt::from(2);
    let huge = power(&two, 2000).unwrap();
    assert_eq!(divide(&huge, &huge), Ok(1.0));
    assert_eq!(divide(&huge, &(&huge * -3)), Ok(-1.0 / 3.0));
    assert!(divide(&huge, &two).is_err());
    assert!(divide(&two, &BigInt::from(0)).is_err());

    let scale = &two << 1074;
    assert_eq!(divide(&BigInt::from(1), &scale), Ok(0.0));
    assert_eq!(divide(&BigInt::from(3), &scale), Ok(f64::from_bits(2)));
    assert_eq!(divide(&BigInt::from(-1), &scale).unwrap().to_bits(), (-0.0f64).to_bits());

    let limit = &two << 52;
    assert_eq!(divide(&(&limit + 1), &limit), Ok(1.0));
    assert_eq!(divide(&(&limit + 3), &limit), Ok(1.0 + 2.0 * f64::EPSILON));
}

/// Conversion to float may round; comparison may not.
#[test]
fn conversions() {
    let n = parse("9_007_199_254_740_993").unwrap();
    assert_eq!(float(&n), Ok(9007199254740992.0));
    assert!(compare(&n, 9007199254740992.0) > 0.0);
    assert!(compare(&n, f64::NAN).is_nan());
    assert!(compare(&BigInt::from(-2), -2.25) > 0.0);
    assert!(parse("2__3").is_none());

    let large = &n << 2000;
    assert!(float(&large).is_err());
    assert!(integer(&large).is_err());
    assert_eq!(divmod(&BigInt::from(7), &BigInt::from(-3)), Ok(((-3).into(), (-2).into())));
}

/// Values on either side of a sign byte, the inline range or exact floating conversion.
fn examples() -> Vec<Num> {
    let mut all = vec![Num::from(0), Num::from(-1), Num::from(1)];
    for bits in [7_usize, 8, 15, 31, 53, 61, 62, 63, 64, 65, 200] {
        let n = Num::from(1) << bits;
        for signed in [&n, &-&n] {
            all.extend([signed - 1, signed.clone(), signed + 1]);
        }
    }
    all
}

/// The compact and wide forms agree on signed bytes, ordering, display and numeric conversions.
#[test]
fn representations() {
    assert!(std::mem::size_of::<BigInt>() <= 16);
    for value in examples() {
        let n = BigInt::from(value.clone());
        assert_eq!(n.small(), value.to_i64());
        assert_eq!(n.bits(), value.bits());
        assert_eq!(n.to_string(), value.to_string());
        assert_eq!(n.to_str_radix(16), value.to_str_radix(16));
        assert_eq!(n.to_signed_bytes_le(), value.to_signed_bytes_le());
        assert_eq!(BigInt::from_signed_bytes_le(&value.to_signed_bytes_le()), n);

        let f = value.to_f64().unwrap();
        assert_eq!(float(&n), Ok(f));
        assert_eq!(number(f).unwrap().to_num().as_ref(), &Num::from_f64(f).unwrap());
        assert_eq!(absolute(&n).to_num().as_ref(), &value.abs());
        assert_eq!((-&n).to_num().as_ref(), &-&value);
        assert_eq!(n.to_num().as_ref(), &value);
        assert_eq!(matches!(n.to_num(), Cow::Owned(_)), n.small().is_some());
        assert_eq!(Num::from(n), value);
    }
}

/// All combinations of sign, size, promotion and cancellation.
#[test]
fn arithmetic() {
    let all = examples();
    for x in &all {
        let a = BigInt::from(x.clone());
        for y in &all {
            let b = BigInt::from(y.clone());
            assert_eq!(a.cmp(&b), x.cmp(y));
            assert_eq!(Num::from(&a + &b), x + y);
            assert_eq!(Num::from(&a - &b), x - y);
            assert_eq!(Num::from(&a * &b), x * y);

            assert_eq!(Num::from(&a & &b), x & y);
            assert_eq!(Num::from(&a | &b), x | y);
            assert_eq!(Num::from(&a ^ &b), x ^ y);

            if *y == Num::from(0) {
                assert!(divmod(&a, &b).is_err());
                assert!(remainder(&a, &b).is_err());
            } else {
                let (q, r) = x.div_mod_floor(y);
                assert_eq!(divmod(&a, &b), Ok((q.into(), r.clone().into())));
                assert_eq!(remainder(&a, &b), Ok(r.into()));
            }
        }
    }
}

/// Shifts check discarded high bits and retain the sign on large right shifts.
#[test]
fn shifts() {
    for x in examples() {
        let n = BigInt::from(x.clone());
        for bits in [0, 1, 2, 31, 62, 63, 64, 100, 201] {
            assert_eq!(Num::from(left(&n, bits).unwrap()), &x << bits);
            assert_eq!(Num::from(right(&n, bits).unwrap()), &x >> bits);
        }
    }
}

/// A promoted value reduced to a word finds the original key again.
#[test]
fn promoted_keys() {
    let max = BigInt::from(i64::MAX);
    let wide = &max + 1;
    let mut map = HashMap::new();
    map.insert(max.clone(), 3);
    map.insert(wide.clone(), 4);
    assert_eq!(map[&(&wide - 1)], 3);
    assert_eq!(map[&-&BigInt::from(i64::MIN)], 4);
    assert_eq!(hash(&(&wide - 1)), hash(&max));
    assert_eq!(hash(&wide), 4);
    assert_eq!(hash(&BigInt::from(-1)), -2);
}

/// Decimal rounding crosses both ends of the inline range.
#[test]
fn rounding() {
    for (x, y) in [(15, 20), (-15, -20), (25, 20), (-25, -20)] {
        assert_eq!(round(&BigInt::from(x), -1), BigInt::from(y));
    }
    let above = Num::from(i64::MAX) + 3_i32;
    assert_eq!(round(&i64::MAX.into(), -1), BigInt::from(above));
    assert_eq!(round(&i64::MIN.into(), -1), -round(&i64::MAX.into(), -1));
    assert_eq!(round(&i64::MIN.into(), i64::MIN), 0.into());
}
