//! What is taken out of a set.

/// Takes something out of a set, or stops and names the line. The others stay in their order.
pub fn remove_member<T, Q>(all: &mut carnelian_std::Set<T>, one: &Q, line: u32)
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<T>,
{
    if !all.remove(one) {
        panic!("{FILE}:{line}: {one:?} is not in the set");
    }
}
