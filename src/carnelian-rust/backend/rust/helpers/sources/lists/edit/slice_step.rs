//! Stepped slices of a list or bytes.

/// Copies the items at `from:to:step`, or stops when `step` is 0.
pub fn slice_step<T: Clone>(
    all: &[T],
    from: Option<i64>,
    to: Option<i64>,
    step: i64,
    line: u32,
) -> Vec<T> {
    slice_indices(all.len(), from, to, step, line).into_iter().map(|at| all[at].clone()).collect()
}
