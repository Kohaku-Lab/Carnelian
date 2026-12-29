//! Left-aligning a text within a width.

/// Pads a text on the right with one character up to `width` characters.
pub fn ljust(text: &str, width: i64, fill: &str, line: u32) -> String {
    let mut chars = fill.chars();
    let (Some(pad), None) = (chars.next(), chars.next()) else {
        panic!("{FILE}:{line}: the fill character must be exactly one character");
    };

    let len = text.chars().count() as i64;
    if width <= len {
        return text.to_owned();
    }
    let needed = (width - len) as usize;
    let mut out = String::with_capacity(text.len() + needed * pad.len_utf8());
    out.push_str(text);
    for _ in 0..needed {
        out.push(pad);
    }
    out
}
