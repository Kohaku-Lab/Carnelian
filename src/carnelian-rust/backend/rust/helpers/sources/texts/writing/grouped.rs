//! Commas between the thousands.

/// The text of a number with a comma before every three digits of its whole part.
pub fn grouped(number: &str) -> String {
    let start = usize::from(number.starts_with('-'));
    let end = number.find('.').unwrap_or(number.len());
    let digits = &number[start..end];
    if !digits.bytes().all(|one| one.is_ascii_digit()) {
        return number.to_owned();
    }

    let mut out = number[..start].to_owned();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out + &number[end..]
}
