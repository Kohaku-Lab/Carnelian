//! What is taken out of a set.

/// Takes something out of a set, or stops and names the line. The others stay in their order.
pub fn remove_member<T, Q>(all: &mut indexmap::IndexSet<T>, one: &Q, line: u32)
where
    Q: ?Sized + std::fmt::Debug + std::hash::Hash + indexmap::Equivalent<T>,
{
    if !all.shift_remove(one) {
        panic!("{FILE}:{line}: {one:?} is not in the set");
    }
}
