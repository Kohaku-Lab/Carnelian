//! Indices selected by a stepped slice.

/// Every index chosen by `from:to:step` in a sequence of `len` items, or a stop when `step` is 0.
pub fn slice_indices(
    len: usize,
    from: Option<i64>,
    to: Option<i64>,
    step: i64,
    line: u32,
) -> Vec<usize> {
    if step == 0 {
        panic!("{FILE}:{line}: slice step cannot be zero");
    }
    let len = len as i64;
    let mut out = Vec::new();

    if step > 0 {
        let clamp = |at: i64| if at < 0 { (at + len).max(0) } else { at.min(len) };
        let (mut at, end) = (from.map_or(0, clamp), to.map_or(len, clamp));
        while at < end {
            out.push(at as usize);
            match at.checked_add(step) {
                Some(next) => at = next,
                None => break,
            }
        }
        return out;
    }

    let clamp = |at: i64| if at < 0 { (at + len).max(-1) } else { at.min(len - 1) };
    let (mut at, end) = (from.map_or(len - 1, clamp), to.map_or(-1, clamp));
    while at > end {
        out.push(at as usize);
        match at.checked_add(step) {
            Some(next) => at = next,
            None => break,
        }
    }
    out
}
