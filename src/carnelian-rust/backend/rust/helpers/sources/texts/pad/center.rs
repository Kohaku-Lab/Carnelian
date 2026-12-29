//! Centering a text within a width.

/// Centers a text within `width` characters using one fill character, matching Python tie-breaking.
pub fn center(text: &str, width: i64, fill: &str, line: u32) -> String {
    let mut chars = fill.chars();
    let (Some(pad), None) = (chars.next(), chars.next()) else {
        panic!("{FILE}:{line}: the fill character must be exactly one character");
    };

    let len = text.chars().count() as i64;
    if width <= len {
        return text.to_owned();
    }
    let margin = width - len;
    let left = (margin / 2 + (margin & width & 1)) as usize;
    let right = margin as usize - left;

    let mut out = String::with_capacity(text.len() + margin as usize * pad.len_utf8());
    for _ in 0..left {
        out.push(pad);
    }
    out.push_str(text);
    for _ in 0..right {
        out.push(pad);
    }
    out
}
