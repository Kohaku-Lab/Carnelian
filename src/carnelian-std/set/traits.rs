//! What a set has in common with the other types of Rust.

use std::fmt::{Debug, Formatter};
use std::hash::{BuildHasher, Hash};

use crate::set::{IntoMembers, Members, Set};

impl<T, S: Default> Default for Set<T, S> {
    fn default() -> Self {
        Self { all: Default::default() }
    }
}

impl<T: Debug, S> Debug for Set<T, S> {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        out.debug_set().entries(self).finish()
    }
}

/// Two sets are equal when they have the same members, in any order.
impl<T: Hash + Eq, S: BuildHasher> PartialEq for Set<T, S> {
    fn eq(&self, other: &Self) -> bool {
        self.all == other.all
    }
}

impl<T: Hash + Eq, S: BuildHasher> Eq for Set<T, S> {}

impl<T, S> IntoIterator for Set<T, S> {
    type Item = T;
    type IntoIter = IntoMembers<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.all.into_keys()
    }
}

impl<'a, T, S> IntoIterator for &'a Set<T, S> {
    type Item = &'a T;
    type IntoIter = Members<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: Hash + Eq, S: BuildHasher> Extend<T> for Set<T, S> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, members: I) {
        self.all.extend(members.into_iter().map(|one| (one, ())));
    }
}

impl<T: Hash + Eq, S: BuildHasher + Default> FromIterator<T> for Set<T, S> {
    fn from_iter<I: IntoIterator<Item = T>>(members: I) -> Self {
        let mut made = Self::default();
        made.extend(members);
        made
    }
}

impl<T: Hash + Eq, const N: usize> From<[T; N]> for Set<T> {
    fn from(members: [T; N]) -> Self {
        members.into_iter().collect()
    }
}

#[cfg(feature = "indexmap")]
impl<T: Hash + Eq, S, R: BuildHasher + Default> From<Set<T, S>> for indexmap::IndexSet<T, R> {
    fn from(set: Set<T, S>) -> Self {
        set.into_iter().collect()
    }
}

#[cfg(feature = "indexmap")]
impl<T: Hash + Eq, S, R: BuildHasher + Default> From<indexmap::IndexSet<T, S>> for Set<T, R> {
    fn from(set: indexmap::IndexSet<T, S>) -> Self {
        set.into_iter().collect()
    }
}
