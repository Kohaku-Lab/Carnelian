//! In-place difference of a set.

/// Removes every member of `other` from `all`.
pub fn subtract_set<T: std::hash::Hash + Eq>(
    all: &mut carnelian_std::Set<T>,
    other: &carnelian_std::Set<T>,
) {
    all.retain(|one| !other.contains(one));
}
