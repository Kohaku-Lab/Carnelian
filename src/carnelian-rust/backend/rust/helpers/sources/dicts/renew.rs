//! A value of a dict that comes from the one before.

/// Gives a key the value that `make` makes of the one that is there, if there is one.
pub fn renew<K, V, Q>(
    all: &mut carnelian_std::Dict<K, V>,
    key: &Q,
    make: impl FnOnce(Option<&V>) -> V,
) where
    K: std::hash::Hash + Eq,
    Q: ?Sized + std::hash::Hash + carnelian_std::Equivalent<K> + ToOwned<Owned = K>,
{
    match all.get_mut(key) {
        Some(value) => *value = make(Some(value)),
        None => {
            all.insert(key.to_owned(), make(None));
        }
    }
}
