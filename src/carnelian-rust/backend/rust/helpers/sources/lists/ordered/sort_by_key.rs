//! Stable sorting by a field of each item.

/// Reads each key once, in the original order, and keeps it beside the value.
pub fn sort_by_key<T, K>(
    all: &mut Vec<T>,
    key: impl Fn(&T) -> K,
    order: impl Fn(&K, &K) -> std::cmp::Ordering,
) {
    let mut pairs: Vec<_> = all.drain(..).map(|one| (key(&one), one)).collect();
    pairs.sort_by(|a, b| order(&a.0, &b.0));
    all.extend(pairs.into_iter().map(|pair| pair.1));
}
