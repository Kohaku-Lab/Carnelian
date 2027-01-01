//! Integer digits in a given base, or the base indicated by a prefix.

/// The signed value of a text containing ASCII digits and optional separators.
pub fn parse_base(text: &str, base: i64) -> Result<i64, ParseError> {
    let error = |message| ParseError { __prior: Vec::new(), message };
    if base != 0 && !(2..=36).contains(&base) {
        return Err(error(format!("the base must be 0 or 2 to 36, not {base}")));
    }

    let word = strip(text);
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
    let all_zeros = base == 0 && prefix.is_none() && digits.starts_with('0');
    let valid = digits.split('_').all(|part| {
        !part.is_empty() && part.chars().all(|c| c.is_digit(radix) && (!all_zeros || c == '0'))
    });

    if !valid {
        return Err(error(format!("{text:?} is no int in base {radix}")));
    }

    let mut number = 0_i64;
    let negative = word.starts_with('-');
    for digit in digits.chars().filter_map(|c| c.to_digit(radix)) {
        let delta = if negative { -i64::from(digit) } else { i64::from(digit) };
        number = number.checked_mul(i64::from(radix)).and_then(|n| n.checked_add(delta))
            .ok_or_else(|| error(format!("{text:?} does not fit into int")))?;
    }
    Ok(number)
}
