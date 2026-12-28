//! Lists in the order of something else.

/// Puts a list in the order of its keys. Items with equal keys stay as they were.
pub fn sort_by_keys<T, K>(
    all: &mut Vec<T>,
    keys: Vec<K>,
    order: impl Fn(&K, &K) -> std::cmp::Ordering,
) {
    let mut pairs: Vec<(K, T)> = keys.into_iter().zip(all.drain(..)).collect();
    pairs.sort_by(|a, b| order(&a.0, &b.0));
    all.extend(pairs.into_iter().map(|pair| pair.1));
}
