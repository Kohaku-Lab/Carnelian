//! Replacing occurrences of one byte subsequence with another.

/// Replaces every non-overlapping occurrence of `old` in `data` with `new`.
pub fn bytes_replace(data: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    if old.is_empty() {
        let mut out = Vec::with_capacity(data.len() + new.len() * (data.len() + 1));
        out.extend_from_slice(new);
        for &byte in data {
            out.push(byte);
            out.extend_from_slice(new);
        }
        return out;
    }

    let (mut out, mut at) = (Vec::with_capacity(data.len()), 0);
    while at + old.len() <= data.len() {
        if &data[at..at + old.len()] == old {
            out.extend_from_slice(new);
            at += old.len();
        } else {
            out.push(data[at]);
            at += 1;
        }
    }

    out.extend_from_slice(&data[at..]);
    out
}
