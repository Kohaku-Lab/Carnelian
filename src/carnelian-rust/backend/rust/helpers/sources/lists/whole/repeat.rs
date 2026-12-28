//! Lists that come several times.

/// A new list with the items as often as `times` says.
pub fn repeat<T: Clone>(all: &[T], times: i64) -> Vec<T> {
    (0..times).flat_map(|_| all.iter().cloned()).collect()
}
