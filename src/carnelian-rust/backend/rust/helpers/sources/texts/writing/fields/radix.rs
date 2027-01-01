//! The digits of a signed integer in another base.

/// A sign and the digits of the magnitude, including the smallest integer.
pub fn radix(value: i64, base: u32) -> String {
    let magnitude = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    match base {
        2 => format!("{sign}{magnitude:b}"),
        8 => format!("{sign}{magnitude:o}"),
        _ => format!("{sign}{magnitude:x}"),
    }
}
