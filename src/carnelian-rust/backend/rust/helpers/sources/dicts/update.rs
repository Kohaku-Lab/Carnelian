//! Putting every entry of one dict into another.

/// Inserts every entry of `other` into `all`, overwriting keys that are already there.
pub fn dict_update<K: std::hash::Hash + Eq + Clone, V: Clone>(
    all: &mut carnelian_std::Dict<K, V>,
    other: &carnelian_std::Dict<K, V>,
) {
    all.reserve(other.len());
    for (key, value) in other {
        all.insert(key.clone(), value.clone());
    }
}
