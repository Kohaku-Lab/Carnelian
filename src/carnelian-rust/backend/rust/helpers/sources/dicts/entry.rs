//! Entries of a dict.

/// The value for a key, or a stop that names the line.
pub fn entry<'a, K, V, Q>(all: &'a carnelian_std::Dict<K, V>, key: &Q, line: u32) -> &'a V
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<K>,
{
    match all.get(key) {
        Some(value) => value,
        None => panic!("{FILE}:{line}: there is no key {key:?}"),
    }
}
