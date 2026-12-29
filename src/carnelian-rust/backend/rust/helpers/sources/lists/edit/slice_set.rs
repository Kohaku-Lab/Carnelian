//! Replacing a slice of a list in place.

/// Replaces the items at `from:to:step` with `values`.
pub fn slice_set<T>(
    all: &mut Vec<T>,
    from: Option<i64>,
    to: Option<i64>,
    step: Option<i64>,
    values: Vec<T>,
    line: u32,
) {
    let step = step.unwrap_or(1);
    if step == 1 {
        let len = all.len() as i64;
        let clamp = |at: i64| (if at < 0 { (at + len).max(0) } else { at.min(len) }) as usize;
        let start = from.map_or(0, clamp);
        let end = to.map_or(all.len(), clamp).max(start);
        all.splice(start..end, values);
        return;
    }

    let indices = slice_indices(all.len(), from, to, step, line);
    if values.len() != indices.len() {
        panic!(
            "{FILE}:{line}: attempt to assign sequence of size {} to extended slice of size {}",
            values.len(),
            indices.len()
        );
    }
    for (at, value) in indices.into_iter().zip(values) {
        all[at] = value;
    }
}
