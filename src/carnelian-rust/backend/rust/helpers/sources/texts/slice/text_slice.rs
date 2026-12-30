//! Stretches of characters from a text.

/// The characters from `from` up to `to`, counted from the end when negative.
pub fn text_slice(text: &str, from: i64, to: i64) -> &str {
    if from >= 0 && to >= 0 {
        return text_slice_forward(text, from, to);
    }
    if text.is_ascii() {
        let count = text.len() as i64;
        let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
        let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
        return if start >= end { "" } else { &text[start..end] };
    }

    let count = text.chars().count() as i64;
    let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
    let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
    if start >= end {
        return "";
    }

    let mut iter = text.char_indices();
    let Some((first, _)) = iter.nth(start) else {
        return "";
    };
    let last = iter.nth(end - start - 1).map_or(text.len(), |(byte, _)| byte);
    &text[first..last]
}

/// Slices `text[from:to]` when both bounds are non-negative, without counting the whole string.
fn text_slice_forward(text: &str, from: i64, to: i64) -> &str {
    let Ok(start) = usize::try_from(from) else {
        return "";
    };
    if from >= to || start >= text.len() {
        return "";
    }

    if to == i64::MAX && text.as_bytes()[..start].is_ascii() {
        return &text[start..];
    }
    let end = usize::try_from(to).map_or(text.len(), |to| to.min(text.len()));
    if text.as_bytes()[..end].is_ascii() {
        return &text[start..end];
    }

    let mut iter = text.char_indices();
    let Some((first, _)) = iter.nth(start) else {
        return "";
    };
    if to == i64::MAX {
        return &text[first..];
    }
    let last = usize::try_from(to - from - 1)
        .ok()
        .and_then(|step| iter.nth(step))
        .map_or(text.len(), |(byte, _)| byte);
    &text[first..last]
}
