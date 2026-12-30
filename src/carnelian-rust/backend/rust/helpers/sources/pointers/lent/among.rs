//! The items of a list, to compare them with an object that is only lent.

/// An item of a list.
pub struct Among<'a, K>(&'a K);

impl<T, K: carnelian_std::own::At<T>> PartialEq<Seen<'_, T>> for Among<'_, K> {
    /// Whether the item is that object, or equal to it.
    fn eq(&self, other: &Seen<'_, T>) -> bool {
        other.is(self.0)
    }
}

/// All items of a list. None is compared before it is asked for.
pub fn among<K>(all: &[K]) -> Vec<Among<'_, K>> {
    all.iter().map(Among).collect()
}
