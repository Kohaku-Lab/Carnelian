//! Searching for a byte subsequence from either end.

/// The byte index of the first or last occurrence of `needle` in `data[start:end]`, or `-1`.
pub fn bytes_find(data: &[u8], needle: &[u8], start: i64, end: i64, from_right: bool) -> i64 {
    let count = data.len() as i64;
    let end = if end > count { count } else if end < 0 { (end + count).max(0) } else { end };
    let start = if start < 0 { (start + count).max(0) } else { start };
    if start > end {
        return -1;
    }

    let slice = &data[start as usize..end as usize];
    if needle.is_empty() {
        return if from_right { end } else { start };
    }
    if needle.len() > slice.len() {
        return -1;
    }

    let (first, tail, mut bound) = (needle[0], &needle[1..], slice.len() - needle.len() + 1);
    if from_right {
        while let Some(pos) = slice[..bound].iter().rposition(|&byte| byte == first) {
            if &slice[pos + 1..pos + needle.len()] == tail {
                return start + pos as i64;
            }
            bound = pos;
        }
        return -1;
    }

    let mut at = 0;
    while let Some(step) = slice[at..bound].iter().position(|&byte| byte == first) {
        let pos = at + step;
        if &slice[pos + 1..pos + needle.len()] == tail {
            return start + pos as i64;
        }
        at = pos + 1;
    }
    -1
}
