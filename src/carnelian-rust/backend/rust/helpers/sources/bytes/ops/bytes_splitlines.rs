//! Splitting bytes at ASCII line boundaries.

/// Splits `data` at `\n`, `\r\n`, and `\r`, keeping line endings when `keep_ends` is true.
pub fn bytes_splitlines(data: &[u8], keep_ends: bool) -> Vec<Vec<u8>> {
    let (mut lines, mut start, mut at) = (Vec::new(), 0, 0);

    while at < data.len() {
        if data[at] != b'\n' && data[at] != b'\r' {
            at += 1;
            continue;
        }

        let end = if data[at] == b'\r' && data.get(at + 1) == Some(&b'\n') { at + 2 } else { at + 1 };
        lines.push(data[start..if keep_ends { end } else { at }].to_vec());
        start = end;
        at = end;
    }

    if start < data.len() {
        lines.push(data[start..].to_vec());
    }
    lines
}
