//! In-place symmetric difference of a set.

/// Updates `all` in place to hold members in either set, but not in both.
pub fn differ_set<T: std::hash::Hash + Eq + Clone>(
    all: &mut carnelian_std::Set<T>,
    other: &carnelian_std::Set<T>,
) {
    for one in other {
        if !all.remove(one) {
            all.insert(one.clone());
        }
    }
}
