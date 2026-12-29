//! Counting non-overlapping occurrences of a byte subsequence.

/// How many non-overlapping times `needle` appears in `data[start:end]`.
pub fn bytes_count(data: &[u8], needle: &[u8], start: i64, end: i64) -> i64 {
    let count = data.len() as i64;
    let end = if end > count { count } else if end < 0 { (end + count).max(0) } else { end };
    let start = if start < 0 { (start + count).max(0) } else { start };
    if start > end {
        return 0;
    }

    let slice = &data[start as usize..end as usize];
    if needle.is_empty() {
        return slice.len() as i64 + 1;
    }

    let (mut found, mut at) = (0_i64, 0);
    while at + needle.len() <= slice.len() {
        if &slice[at..at + needle.len()] == needle {
            found += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    found
}
