//! Entries that are taken out of a dict.

/// Takes out the value for a key, or stops and names the line. The others stay in their order.
pub fn remove<K, V, Q>(all: &mut indexmap::IndexMap<K, V>, key: &Q, line: u32) -> V
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + indexmap::Equivalent<K>,
{
    match all.shift_remove(key) {
        Some(value) => value,
        None => panic!("{FILE}:{line}: there is no key {key:?}"),
    }
}
