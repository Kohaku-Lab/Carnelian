//! Splitting bytes by separator or ASCII whitespace, with an optional limit.

/// Splits `data` at `between` (or ASCII whitespace when `None`), at most `max` times.
pub fn bytes_split(data: &[u8], between: Option<&[u8]>, max: i64, line: u32) -> Vec<Vec<u8>> {
    let Some(sep) = between else {
        return bytes_split_space(data, max);
    };
    if sep.is_empty() {
        panic!("{FILE}:{line}: there is nothing to split at");
    }

    let (mut out, mut at, mut cuts) = (Vec::new(), 0, 0_i64);
    while (max < 0 || cuts < max) && at + sep.len() <= data.len() {
        let Some(offset) = data[at..].windows(sep.len()).position(|one| one == sep) else {
            break;
        };
        out.push(data[at..at + offset].to_vec());
        at += offset + sep.len();
        cuts += 1;
    }

    out.push(data[at..].to_vec());
    out
}

/// Splits `data` on runs of ASCII whitespace, at most `max` times.
fn bytes_split_space(data: &[u8], max: i64) -> Vec<Vec<u8>> {
    let is_space = |b: &u8| matches!(*b, b' ' | b'\t'..=b'\r');
    let mut out = Vec::new();
    let mut at = data.iter().position(|b| !is_space(b)).unwrap_or(data.len());
    let mut cuts = 0_i64;

    while at < data.len() && (max < 0 || cuts < max) {
        let end = data[at..].iter().position(is_space).map_or(data.len(), |n| at + n);
        out.push(data[at..end].to_vec());
        at = data[end..].iter().position(|b| !is_space(b)).map_or(data.len(), |n| end + n);
        cuts += 1;
    }

    if at < data.len() {
        out.push(data[at..].to_vec());
    }
    out
}
