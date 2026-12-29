//! Entries of a dict that change.

/// The value for a key, to change it, or a stop that names the line.
pub fn entry_mut<'a, K, V, Q>(
    all: &'a mut carnelian_std::Dict<K, V>,
    key: &Q,
    line: u32,
) -> &'a mut V
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<K>,
{
    match all.get_mut(key) {
        Some(value) => value,
        None => panic!("{FILE}:{line}: there is no key {key:?}"),
    }
}
