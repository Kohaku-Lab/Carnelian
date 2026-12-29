//! Getting or inserting a default value in a dict.

/// Gives the value for a key, or inserts and returns `default` when the key is missing.
pub fn setdefault<K, V, Q>(all: &mut carnelian_std::Dict<K, V>, key: &Q, default: V) -> V
where
    K: std::hash::Hash + Eq,
    V: Clone,
    Q: ?Sized + std::hash::Hash + carnelian_std::Equivalent<K> + ToOwned<Owned = K>,
{
    match all.get(key) {
        Some(value) => value.clone(),
        None => {
            all.insert(key.to_owned(), default.clone());
            default
        }
    }
}
