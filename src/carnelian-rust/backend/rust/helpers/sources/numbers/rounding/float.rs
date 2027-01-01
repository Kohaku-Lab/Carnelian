//! Decimal rounding of a binary float.

/// Rounds the exact input to the requested decimal place before converting back to binary.
pub fn round_float(value: f64, digits: i64, line: u32) -> f64 {
    if !value.is_finite() || value == 0.0 || digits > 323 {
        return value;
    }
    if digits < -308 {
        return 0.0_f64.copysign(value);
    }

    let decimal = if digits >= 0 {
        let places = digits as usize;
        format!("{value:.places$}")
    } else {
        round_left(value, (-digits) as usize)
    };
    let rounded = decimal.parse::<f64>().expect("decimal float");
    if !rounded.is_finite() {
        panic!("{FILE}:{line}: the rounded value is too large for a float");
    }
    rounded.copysign(value)
}

/// Rounding to tens, hundreds and larger units, including a tie between zero and one unit.
fn round_left(value: f64, places: usize) -> String {
    let whole = format!("{:.0}", value.abs().trunc());
    if whole.len() > places {
        let after = whole.len() - places - 1;
        return format!("{value:.after$e}");
    }

    let more = value.fract() != 0.0 || whole[1..].bytes().any(|digit| digit != b'0');
    let first = whole.as_bytes()[0];
    if whole.len() == places && (first > b'5' || first == b'5' && more) {
        format!("1e{places}")
    } else {
        "0".to_owned()
    }
}
