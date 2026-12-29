//! Entries that are taken out of a dict.

/// Takes out the value for a key, or stops and names the line. The others stay in their order.
pub fn remove<K, V, Q>(all: &mut carnelian_std::Dict<K, V>, key: &Q, line: u32) -> V
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<K>,
{
    match all.remove(key) {
        Some(value) => value,
        None => panic!("{FILE}:{line}: there is no key {key:?}"),
    }
}
