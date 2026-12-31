//! Sorting a list by keys with an observable comparison.

/// Each key moves with the item it belongs to.
pub fn keys_by_less<T, K>(all: &mut Vec<T>, keys: Vec<K>, reverse: bool, less: impl Fn(&K, &K) -> bool) {
    let mut pairs: Vec<_> = keys.into_iter().zip(all.drain(..)).collect();
    by_less(&mut pairs, reverse, |a, b| less(&a.0, &b.0));
    all.extend(pairs.into_iter().map(|pair| pair.1));
}
