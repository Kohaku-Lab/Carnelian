//! Lists behind each other.

/// A new list with the items of both.
pub fn join<T: Clone>(first: &[T], second: &[T]) -> Vec<T> {
    let mut all = first.to_vec();
    all.extend_from_slice(second);
    all
}
