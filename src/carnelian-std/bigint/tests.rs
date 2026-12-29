//! Rounding, signs, and range checks for arbitrary-size integers.

use super::{compare, divide, divmod, float, integer, parse, power, BigInt};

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
