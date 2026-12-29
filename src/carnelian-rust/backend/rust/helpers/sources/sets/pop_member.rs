//! Taking a member out of a set.

/// Takes out the last member of a set, or stops and names the line.
pub fn pop_member<T>(all: &mut carnelian_std::Set<T>, line: u32) -> T {
    match all.pop_last() {
        Some(one) => one,
        None => panic!("{FILE}:{line}: the set is empty"),
    }
}
