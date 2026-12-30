//! Splitting bytes by separator or ASCII whitespace, with an optional limit.

/// Splits `data` at `between` (or ASCII whitespace when `None`), at most `max` times.
pub fn bytes_split(data: &[u8], between: Option<&[u8]>, max: i64, line: u32) -> Vec<Vec<u8>> {
    let Some(sep) = between else {
        return bytes_split_space(data, max);
    };
    if sep.is_empty() {
        panic!("{FILE}:{line}: there is nothing to split at");
    }

    let (mut out, mut at, mut cuts, mut scan) = (Vec::new(), 0, 0_i64, 0);
    let (first, tail, limit) = (sep[0], &sep[1..], data.len().saturating_sub(sep.len()) + 1);
    while sep.len() <= data.len() && (max < 0 || cuts < max) && scan < limit {
        let Some(step) = data[scan..limit].iter().position(|&byte| byte == first) else {
            break;
        };

        let hit = scan + step;
        if &data[hit + 1..hit + sep.len()] == tail {
            out.push(data[at..hit].to_vec());
            at = hit + sep.len();
            scan = at;
            cuts += 1;
        } else {
            scan = hit + 1;
        }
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
