//! Replacing occurrences of one byte subsequence with another.

/// Replaces up to `count` non-overlapping occurrences, or all for a negative count.
pub fn bytes_replace(data: &[u8], old: &[u8], new: &[u8], count: i64) -> Vec<u8> {
    let mut left = usize::try_from(count).unwrap_or(usize::MAX);
    if old.is_empty() {
        let gaps = left.min(data.len() + 1);
        let mut out = Vec::with_capacity(data.len() + new.len() * gaps);
        for i in 0..gaps {
            out.extend_from_slice(new);
            if let Some(&byte) = data.get(i) {
                out.push(byte);
            }
        }

        out.extend_from_slice(&data[gaps.min(data.len())..]);
        return out;
    }

    if old.len() > data.len() {
        return data.to_vec();
    }

    let (mut out, mut copied, mut scan) = (Vec::with_capacity(data.len()), 0, 0);
    let (first, tail, limit) = (old[0], &old[1..], data.len() - old.len() + 1);
    while scan < limit && left != 0 {
        let Some(step) = data[scan..limit].iter().position(|&byte| byte == first) else {
            break;
        };

        let hit = scan + step;
        if &data[hit + 1..hit + old.len()] == tail {
            out.extend_from_slice(&data[copied..hit]);
            out.extend_from_slice(new);
            left -= 1;
            copied = hit + old.len();
            scan = copied;
        } else {
            scan = hit + 1;
        }
    }

    out.extend_from_slice(&data[copied..]);
    out
}
