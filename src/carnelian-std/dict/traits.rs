//! What a dict has in common with the other types of Rust.

use std::fmt::{Debug, Formatter};
use std::hash::{BuildHasher, Hash};
use std::ops::{BitOr, Index};

use hashbrown::Equivalent;

use crate::dict::Dict;

impl<K, V, S: Default> Default for Dict<K, V, S> {
    fn default() -> Self {
        Self::with_capacity_and_hasher(0, S::default())
    }
}

impl<K: Debug, V: Debug, S> Debug for Dict<K, V, S> {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        out.debug_map().entries(self).finish()
    }
}

/// Two dicts are equal when each has the entries of the other, in any order.
impl<K: Hash + Eq, V: PartialEq, S: BuildHasher> PartialEq for Dict<K, V, S> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self.iter().all(|(key, value)| other.get(key).is_some_and(|one| value == one))
    }
}

impl<K: Hash + Eq, V: Eq, S: BuildHasher> Eq for Dict<K, V, S> {}

impl<K, V, Q: ?Sized + Hash + Equivalent<K>, S: BuildHasher> Index<&Q> for Dict<K, V, S> {
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("there is no such key")
    }
}

impl<K: Hash + Eq, V, S: BuildHasher> Extend<(K, V)> for Dict<K, V, S> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) {
        let entries = entries.into_iter();
        self.reserve(entries.size_hint().0);
        entries.for_each(|(key, value)| {
            self.insert(key, value);
        });
    }
}

impl<K: Hash + Eq, V, S: BuildHasher + Default> FromIterator<(K, V)> for Dict<K, V, S> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut made = Self::default();
        made.extend(entries);
        made
    }
}

impl<K: Hash + Eq, V, const N: usize> From<[(K, V); N]> for Dict<K, V> {
    fn from(entries: [(K, V); N]) -> Self {
        entries.into_iter().collect()
    }
}

/// What is in either dict; the second wins where both have a key.
impl<K: Hash + Eq + Clone, V: Clone, S: BuildHasher + Default> BitOr for &Dict<K, V, S> {
    type Output = Dict<K, V, S>;

    fn bitor(self, other: Self) -> Dict<K, V, S> {
        let mut made = Dict::with_capacity_and_hasher(self.len().max(other.len()), S::default());
        for (key, value) in self {
            made.insert(key.clone(), value.clone());
        }
        for (key, value) in other {
            made.insert(key.clone(), value.clone());
        }
        made
    }
}
