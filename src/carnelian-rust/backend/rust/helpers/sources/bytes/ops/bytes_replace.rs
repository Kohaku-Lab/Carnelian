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

    if old.len() > data.len() {
        return data.to_vec();
    }

    let (mut out, mut copied, mut scan) = (Vec::with_capacity(data.len()), 0, 0);
    let (first, tail, limit) = (old[0], &old[1..], data.len() - old.len() + 1);
    while scan < limit {
        let Some(step) = data[scan..limit].iter().position(|&byte| byte == first) else {
            break;
        };

        let hit = scan + step;
        if &data[hit + 1..hit + old.len()] == tail {
            out.extend_from_slice(&data[copied..hit]);
            out.extend_from_slice(new);
            copied = hit + old.len();
            scan = copied;
        } else {
            scan = hit + 1;
        }
    }

    out.extend_from_slice(&data[copied..]);
    out
}
