//! In-place intersection of a set.

/// Keeps only members of `all` that are also in `other`.
pub fn intersect_set<T: std::hash::Hash + Eq>(
    all: &mut carnelian_std::Set<T>,
    other: &carnelian_std::Set<T>,
) {
    all.retain(|one| other.contains(one));
}
