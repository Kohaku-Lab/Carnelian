//! Trimming bytes from either or both ends of a byte slice.

/// Removes leading and/or trailing bytes in `chars` (or ASCII whitespace when `None`).
pub fn bytes_strip<'a>(
    data: &'a [u8],
    chars: Option<&[u8]>,
    left: bool,
    right: bool,
) -> &'a [u8] {
    let matches = |b: &u8| match chars {
        Some(set) => set.contains(b),
        None => matches!(*b, b' ' | b'\t'..=b'\r'),
    };

    let start = if left { data.iter().position(|b| !matches(b)).unwrap_or(data.len()) } else { 0 };
    let rest = &data[start..];
    let end = if right {
        rest.iter().rposition(|b| !matches(b)).map_or(0, |at| at + 1)
    } else {
        rest.len()
    };
    &rest[..end]
}
