//! Two sets: what they have in common, and what not.

use std::hash::{BuildHasher, Hash};
use std::ops::{BitAnd, BitOr, BitXor, Sub};

use crate::set::Set;

impl<T: Hash + Eq, S: BuildHasher> Set<T, S> {
    /// Whether every member is one of the other set, too.
    pub fn is_subset(&self, other: &Self) -> bool {
        self.len() <= other.len() && self.iter().all(|one| other.contains(one))
    }

    /// Whether every member of the other set is one of this, too.
    pub fn is_superset(&self, other: &Self) -> bool {
        other.is_subset(self)
    }

    /// Whether every member is one of the other set, and the other has more.
    pub fn is_proper_subset(&self, other: &Self) -> bool {
        self.len() < other.len() && self.iter().all(|one| other.contains(one))
    }

    /// Whether every member of the other set is one of this, and this has more.
    pub fn is_proper_superset(&self, other: &Self) -> bool {
        other.is_proper_subset(self)
    }

    /// Whether they have no member in common.
    pub fn is_disjoint(&self, other: &Self) -> bool {
        self.iter().all(|one| !other.contains(one))
    }
}

/// What is in one of them.
impl<T: Hash + Eq + Clone, S: BuildHasher + Default> BitOr for &Set<T, S> {
    type Output = Set<T, S>;

    fn bitor(self, other: Self) -> Set<T, S> {
        let mut made = Set::with_capacity_and_hasher(self.len().max(other.len()), S::default());
        for one in self.iter().chain(other.iter()) {
            made.insert(one.clone());
        }
        made
    }
}

/// What is in both.
impl<T: Hash + Eq + Clone, S: BuildHasher + Default> BitAnd for &Set<T, S> {
    type Output = Set<T, S>;

    fn bitand(self, other: Self) -> Set<T, S> {
        let mut made = Set::with_capacity_and_hasher(self.len().min(other.len()), S::default());
        for one in self.iter() {
            if other.contains(one) {
                made.insert(one.clone());
            }
        }
        made
    }
}

/// What is in the first alone.
impl<T: Hash + Eq + Clone, S: BuildHasher + Default> Sub for &Set<T, S> {
    type Output = Set<T, S>;

    fn sub(self, other: Self) -> Set<T, S> {
        let mut made = Set::with_capacity_and_hasher(self.len(), S::default());
        for one in self.iter() {
            if !other.contains(one) {
                made.insert(one.clone());
            }
        }
        made
    }
}

/// What is in one of them, and not in both.
impl<T: Hash + Eq + Clone, S: BuildHasher + Default> BitXor for &Set<T, S> {
    type Output = Set<T, S>;

    fn bitxor(self, other: Self) -> Set<T, S> {
        let mut made = Set::with_capacity_and_hasher(self.len().max(other.len()), S::default());
        for one in self.iter().filter(|one| !other.contains(*one)) {
            made.insert(one.clone());
        }
        for one in other.iter().filter(|one| !self.contains(*one)) {
            made.insert(one.clone());
        }
        made
    }
}
