//! Zero-filling texts to a width.

/// Pads a text on the left with `0` up to `width` characters, keeping a leading `+` or `-` first.
pub fn zfill(text: &str, width: i64) -> String {
    let len = text.chars().count() as i64;
    if width <= len {
        return text.to_owned();
    }
    let zeros = (width - len) as usize;
    let mut out = String::with_capacity(text.len() + zeros);

    let rest = if let Some(sign) = text.as_bytes().first().filter(|b| matches!(b, b'+' | b'-')) {
        out.push(*sign as char);
        &text[1..]
    } else {
        text
    };
    for _ in 0..zeros {
        out.push('0');
    }
    out.push_str(rest);
    out
}
