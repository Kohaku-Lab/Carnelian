//! What is in a set.

use std::hash::{BuildHasher, Hash};

use hashbrown::{DefaultHashBuilder, Equivalent};

use crate::dict::{Changed, Dict, IntoKeys, Keys, Walk};

/// Things that are there or not, in the order in which they came.
#[derive(Clone)]
pub struct Set<T, S = DefaultHashBuilder> {
    pub(super) all: Dict<T, (), S>,
}

/// Each member of a set.
pub type Members<'a, T> = Keys<'a, T, ()>;
/// Each member, out of a set that is used up.
pub type IntoMembers<T> = IntoKeys<T, ()>;

impl<T> Set<T> {
    /// A set without members.
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    /// A set without members that has room for so many.
    pub fn with_capacity(count: usize) -> Self {
        Self { all: Dict::with_capacity(count) }
    }
}

impl<T, S> Set<T, S> {
    /// A set without members that has room for so many, using a given hasher.
    pub fn with_capacity_and_hasher(count: usize, hasher: S) -> Self {
        Self { all: Dict::with_capacity_and_hasher(count, hasher) }
    }
    /// How many members there are.
    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// Whether there is no member.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Each member.
    pub fn iter(&self) -> Members<'_, T> {
        self.all.keys()
    }

    /// Begins at the first member.
    pub fn walk(&self) -> Walk {
        self.all.walk()
    }

    /// The next member.
    pub fn next_of(&self, walk: &mut Walk) -> Result<Option<&T>, Changed> {
        Ok(self.all.next_of(walk)?.map(|(one, ())| one))
    }

    /// Takes out every member.
    pub fn clear(&mut self) {
        self.all.clear();
    }

    /// Takes out the member that came last.
    pub fn pop_last(&mut self) -> Option<T> {
        self.all.pop_last().map(|(one, ())| one)
    }

    /// Keeps only the members for which `is_kept` holds.
    pub fn retain(&mut self, mut is_kept: impl FnMut(&T) -> bool) {
        self.all.retain(|one, ()| is_kept(one));
    }
}

impl<T: Hash + Eq, S: BuildHasher> Set<T, S> {
    /// Puts in a member, and says whether it is new. One that is there keeps its place.
    pub fn insert(&mut self, one: T) -> bool {
        self.all.insert(one, ()).is_none()
    }
}

impl<T, S: BuildHasher> Set<T, S> {
    /// Whether something is a member.
    pub fn contains<Q>(&self, one: &Q) -> bool
    where
        Q: ?Sized + Hash + Equivalent<T>,
    {
        self.all.contains_key(one)
    }

    /// Takes out a member, and says whether it was there. The others stay in their order.
    pub fn remove<Q>(&mut self, one: &Q) -> bool
    where
        Q: ?Sized + Hash + Equivalent<T>,
    {
        self.all.remove(one).is_some()
    }
}
