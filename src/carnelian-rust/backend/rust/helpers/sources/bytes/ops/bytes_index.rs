//! Required byte subsequence lookup from either end.

/// The byte index of `needle` in `data[start:end]`, or a stop naming the line.
pub fn bytes_index(
    data: &[u8],
    needle: &[u8],
    start: i64,
    end: i64,
    from_right: bool,
    line: u32,
) -> i64 {
    let found = bytes_find(data, needle, start, end, from_right);
    if found < 0 {
        panic!("{FILE}:{line}: subsection not found");
    }
    found
}
