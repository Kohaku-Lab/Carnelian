//! Floats as text.

/// The shortest text that is read as the same float again.
pub fn float_text(number: f64) -> String {
    if !number.is_finite() {
        return number.to_string().to_lowercase();
    }

    // As few digits as are needed. Of two texts that are as near, the last digit is even.
    let mut text = format!("{number:e}");
    let count = text.bytes().filter(u8::is_ascii_digit).count();
    let end = text.find('e').map_or(0, |at| text[at..].bytes().filter(u8::is_ascii_digit).count());
    let even = format!("{number:.*e}", count - end - 1);
    if even.parse() == Ok(number) {
        text = even;
    }

    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);

    if !(-4..16).contains(&power) {
        let sign = if power < 0 { '-' } else { '+' };
        return format!("{digits}e{sign}{:02}", power.abs());
    }
    let behind = (count - end) as i32 - 1 - power;
    format!("{number:.*}", behind.max(1) as usize)
}
