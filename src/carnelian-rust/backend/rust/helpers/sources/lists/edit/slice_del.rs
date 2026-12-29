//! Deleting a slice of a list in place.

/// Removes the items selected by `from:to:step`.
pub fn slice_del<T>(
    all: &mut Vec<T>,
    from: Option<i64>,
    to: Option<i64>,
    step: Option<i64>,
    line: u32,
) {
    let step = step.unwrap_or(1);
    if step == 1 {
        let len = all.len() as i64;
        let clamp = |at: i64| (if at < 0 { (at + len).max(0) } else { at.min(len) }) as usize;
        let start = from.map_or(0, clamp);
        let end = to.map_or(all.len(), clamp);
        if start < end {
            all.drain(start..end);
        }
        return;
    }

    let mut indices = slice_indices(all.len(), from, to, step, line);
    indices.sort_unstable();
    let mut drop = indices.into_iter().peekable();
    let mut at = 0usize;
    all.retain(|_| {
        let remove = drop.peek() == Some(&at);
        if remove {
            drop.next();
        }
        at += 1;
        !remove
    });
}
