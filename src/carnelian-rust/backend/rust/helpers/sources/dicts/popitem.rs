//! Taking the last entry out of a dict.

/// Takes out the last inserted entry of a dict, or stops and names the line.
pub fn popitem<K, V>(all: &mut carnelian_std::Dict<K, V>, line: u32) -> (K, V) {
    match all.pop_last() {
        Some(entry) => entry,
        None => panic!("{FILE}:{line}: the dict is empty"),
    }
}
